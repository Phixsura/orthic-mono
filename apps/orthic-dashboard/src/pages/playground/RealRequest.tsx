import { useState, useEffect, useRef, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import {
  Send,
  Loader2,
  Clock,
  Zap,
  Settings2,
  Trash2,
  Copy,
  Check,
  AlertCircle,
  Sparkles,
  User,
  RotateCcw,
  Download,
  Plus,
} from 'lucide-react';
import { cn, copyToClipboard } from '@/lib/utils';
import { Card } from '@/components/ui';
import { routesApi, apiKeysApi, Route, ApiKey } from '@/api/console';

// Gateway API URL
const GATEWAY_URL =
  window.__CONFIG__?.GATEWAY_API_URL ||
  import.meta.env.VITE_GATEWAY_API_URL ||
  '/v1';

// Types
interface ChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: Date;
  // Metrics (only for assistant messages)
  metrics?: {
    latency_ms: number;
    tokens_in: number;
    tokens_out: number;
    model: string;
    cost_usd?: number;
  };
  error?: string;
  isStreaming?: boolean;
}

interface ConversationSession {
  id: string;
  name: string;
  messages: ChatMessage[];
  routeId: string;
  apiKeyId: string;
  createdAt: Date;
  updatedAt: Date;
}

// Generate unique ID
const generateId = () => `msg_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;

// Local storage key
const SESSIONS_KEY = 'playground_sessions';

// Load sessions from localStorage
const loadSessions = (): ConversationSession[] => {
  try {
    const data = localStorage.getItem(SESSIONS_KEY);
    if (data) {
      const sessions = JSON.parse(data);
      return sessions.map((s: ConversationSession) => ({
        ...s,
        createdAt: new Date(s.createdAt),
        updatedAt: new Date(s.updatedAt),
        messages: s.messages.map(m => ({ ...m, timestamp: new Date(m.timestamp) })),
      }));
    }
  } catch {
    // localStorage read failure is non-critical
  }
  return [];
};

// Save sessions to localStorage
const saveSessions = (sessions: ConversationSession[]) => {
  try {
    localStorage.setItem(SESSIONS_KEY, JSON.stringify(sessions));
  } catch {
    // localStorage write failure is non-critical
  }
};

export function RealRequestPage() {
  const { t } = useTranslation();
  // State
  const [sessions, setSessions] = useState<ConversationSession[]>(() => loadSessions());
  const [currentSessionId, setCurrentSessionId] = useState<string | null>(
    () => sessions[0]?.id || null
  );
  const [selectedRouteId, setSelectedRouteId] = useState<string>('');
  const [selectedApiKeyId, setSelectedApiKeyId] = useState<string>('');
  const [selectedApiKeySecret, setSelectedApiKeySecret] = useState<string>('');
  const [prompt, setPrompt] = useState('');
  const [systemPrompt, setSystemPrompt] = useState('');
  const [showSettings, setShowSettings] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Model parameters
  const [temperature, setTemperature] = useState(0.7);
  const [maxTokens, setMaxTokens] = useState(1024);
  const [topP, setTopP] = useState(1);
  const [stream, setStream] = useState(true);

  const messagesEndRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const copyTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const abortControllerRef = useRef<AbortController | null>(null);

  // Clean up copy timeout and abort in-flight requests on unmount
  useEffect(() => {
    return () => {
      if (copyTimeoutRef.current) {
        clearTimeout(copyTimeoutRef.current);
      }
      if (abortControllerRef.current) {
        abortControllerRef.current.abort();
      }
    };
  }, []);

  // Current session
  const currentSession = sessions.find(s => s.id === currentSessionId);
  const messages = currentSession?.messages || [];

  // Fetch routes
  const { data: routesData, isLoading: routesLoading } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list({ per_page: 100, enabled: true }),
  });
  const routes = routesData?.data || [];

  // Fetch API keys
  const { data: apiKeysData, isLoading: apiKeysLoading } = useQuery({
    queryKey: ['api-keys'],
    queryFn: () => apiKeysApi.list({ enabled: true }),
  });
  const apiKeys = apiKeysData?.data || [];

  // Save sessions when they change
  useEffect(() => {
    saveSessions(sessions);
  }, [sessions]);

  // Auto-scroll to bottom
  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  // Create new session
  const createNewSession = useCallback(() => {
    const newSession: ConversationSession = {
      id: generateId(),
      name: t('playground.chatSessionName', { num: sessions.length + 1 }),
      messages: [],
      routeId: selectedRouteId,
      apiKeyId: selectedApiKeyId,
      createdAt: new Date(),
      updatedAt: new Date(),
    };
    setSessions(prev => [newSession, ...prev]);
    setCurrentSessionId(newSession.id);
  }, [sessions.length, selectedRouteId, selectedApiKeyId]);

  // Delete session
  const deleteSession = useCallback((id: string) => {
    setSessions(prev => {
      const filtered = prev.filter(s => s.id !== id);
      if (currentSessionId === id) {
        setCurrentSessionId(filtered[0]?.id || null);
      }
      return filtered;
    });
  }, [currentSessionId]);

  // Clear current session messages
  const clearMessages = useCallback(() => {
    if (!currentSessionId) return;
    setSessions(prev => prev.map(s =>
      s.id === currentSessionId
        ? { ...s, messages: [], updatedAt: new Date() }
        : s
    ));
  }, [currentSessionId]);

  // Copy message
  const handleCopy = async (content: string, id: string) => {
    const success = await copyToClipboard(content);
    if (success) {
      setCopiedId(id);
      if (copyTimeoutRef.current) {
        clearTimeout(copyTimeoutRef.current);
      }
      copyTimeoutRef.current = setTimeout(() => setCopiedId(null), 2000);
    }
  };

  // Add message to current session
  const addMessage = useCallback((message: ChatMessage) => {
    setSessions(prev => prev.map(s =>
      s.id === currentSessionId
        ? { ...s, messages: [...s.messages, message], updatedAt: new Date() }
        : s
    ));
  }, [currentSessionId]);

  // Update last message (for streaming)
  const updateLastMessage = useCallback((update: Partial<ChatMessage>) => {
    setSessions(prev => prev.map(s => {
      if (s.id !== currentSessionId) return s;
      const msgs = [...s.messages];
      if (msgs.length > 0) {
        msgs[msgs.length - 1] = { ...msgs[msgs.length - 1], ...update };
      }
      return { ...s, messages: msgs, updatedAt: new Date() };
    }));
  }, [currentSessionId]);

  // Send message
  const handleSend = async () => {
    if (!prompt.trim()) {
      toast.error(t('playground.enterMessage'));
      return;
    }
    if (!selectedRouteId) {
      toast.error(t('playground.selectRouteError'));
      return;
    }
    if (!selectedApiKeySecret) {
      toast.error(t('playground.selectApiKeyError'));
      return;
    }

    // Create session if none exists
    if (!currentSessionId) {
      createNewSession();
    }

    const userMessage: ChatMessage = {
      id: generateId(),
      role: 'user',
      content: prompt.trim(),
      timestamp: new Date(),
    };

    addMessage(userMessage);
    setPrompt('');
    setIsLoading(true);

    // Build messages array
    const chatMessages: { role: string; content: string }[] = [];
    if (systemPrompt) {
      chatMessages.push({ role: 'system', content: systemPrompt });
    }
    // Add conversation history
    messages.forEach(m => {
      if (m.role !== 'system') {
        chatMessages.push({ role: m.role, content: m.content });
      }
    });
    chatMessages.push({ role: 'user', content: userMessage.content });

    const startTime = performance.now();

    // Abort any previous in-flight request
    if (abortControllerRef.current) {
      abortControllerRef.current.abort();
    }
    const abortController = new AbortController();
    abortControllerRef.current = abortController;

    try {
      if (stream) {
        // Streaming request
        const assistantMessage: ChatMessage = {
          id: generateId(),
          role: 'assistant',
          content: '',
          timestamp: new Date(),
          isStreaming: true,
        };
        addMessage(assistantMessage);

        const response = await fetch(`${GATEWAY_URL}/chat/completions`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${selectedApiKeySecret}`,
          },
          body: JSON.stringify({
            model: selectedRouteId,
            messages: chatMessages,
            temperature,
            max_tokens: maxTokens,
            top_p: topP,
            stream: true,
          }),
          signal: abortController.signal,
        });

        if (!response.ok) {
          const errorData = await response.json().catch(() => ({}));
          throw new Error(errorData.error?.message || `Request failed: ${response.status}`);
        }

        const reader = response.body?.getReader();
        const decoder = new TextDecoder();
        let fullContent = '';
        let tokensIn = 0;
        let tokensOut = 0;
        let model = '';

        while (reader) {
          const { done, value } = await reader.read();
          if (done) break;

          const chunk = decoder.decode(value, { stream: true });
          const lines = chunk.split('\n');

          for (const line of lines) {
            if (line.startsWith('data: ')) {
              const data = line.slice(6);
              if (data === '[DONE]') continue;

              try {
                const parsed = JSON.parse(data);
                const delta = parsed.choices?.[0]?.delta?.content || '';
                fullContent += delta;
                model = parsed.model || model;

                // Update streaming message
                updateLastMessage({ content: fullContent });

                // Get usage from final chunk
                if (parsed.usage) {
                  tokensIn = parsed.usage.prompt_tokens || 0;
                  tokensOut = parsed.usage.completion_tokens || 0;
                }
              } catch {
                // Ignore parse errors for SSE
              }
            }
          }
        }

        const latency_ms = Math.round(performance.now() - startTime);

        // Finalize message with metrics
        updateLastMessage({
          content: fullContent,
          isStreaming: false,
          metrics: {
            latency_ms,
            tokens_in: tokensIn,
            tokens_out: tokensOut,
            model,
          },
        });
      } else {
        // Non-streaming request
        const response = await fetch(`${GATEWAY_URL}/chat/completions`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${selectedApiKeySecret}`,
          },
          body: JSON.stringify({
            model: selectedRouteId,
            messages: chatMessages,
            temperature,
            max_tokens: maxTokens,
            top_p: topP,
            stream: false,
          }),
          signal: abortController.signal,
        });

        const latency_ms = Math.round(performance.now() - startTime);

        if (!response.ok) {
          const errorData = await response.json().catch(() => ({}));
          throw new Error(errorData.error?.message || `Request failed: ${response.status}`);
        }

        const data = await response.json();
        const content = data.choices?.[0]?.message?.content || '';

        const assistantMessage: ChatMessage = {
          id: generateId(),
          role: 'assistant',
          content,
          timestamp: new Date(),
          metrics: {
            latency_ms,
            tokens_in: data.usage?.prompt_tokens || 0,
            tokens_out: data.usage?.completion_tokens || 0,
            model: data.model || '',
          },
        };
        addMessage(assistantMessage);
      }
    } catch (error) {
      // Ignore abort errors (component unmount or new request)
      if (error instanceof DOMException && error.name === 'AbortError') {
        return;
      }
      const errorMessage = error instanceof Error ? error.message : 'Unknown error';
      const latency_ms = Math.round(performance.now() - startTime);

      // Add error message
      const assistantMessage: ChatMessage = {
        id: generateId(),
        role: 'assistant',
        content: '',
        timestamp: new Date(),
        error: errorMessage,
        metrics: { latency_ms, tokens_in: 0, tokens_out: 0, model: '' },
      };
      addMessage(assistantMessage);
      toast.error(errorMessage);
    } finally {
      setIsLoading(false);
      inputRef.current?.focus();
    }
  };

  // Handle key press
  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  };

  // Export conversation
  const exportConversation = () => {
    if (!currentSession) return;
    const data = {
      ...currentSession,
      exportedAt: new Date().toISOString(),
    };
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `conversation-${currentSession.id}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  return (
    <div className="h-[calc(100vh-12rem)] flex gap-6">
      {/* Left: Sessions List */}
      <div className="w-64 flex flex-col gap-4">
        <button
          onClick={createNewSession}
          className={cn(
            'flex items-center justify-center gap-2 px-4 py-3 rounded-xl',
            'font-medium transition-all',
            'bg-indigo-600 text-white shadow-sm hover:bg-indigo-700'
          )}
        >
          <Plus className="h-5 w-5" />
          {t('playground.newChat')}
        </button>

        <Card className="flex-1 !p-2 overflow-y-auto">
          <div className="space-y-1">
            {sessions.length === 0 ? (
              <div className="text-center py-8 text-slate-400 text-sm">
                {t('playground.noConversations')}
              </div>
            ) : (
              sessions.map(session => (
                <div
                  key={session.id}
                  onClick={() => setCurrentSessionId(session.id)}
                  className={cn(
                    'group flex items-center justify-between px-3 py-2 rounded-lg cursor-pointer transition-all',
                    currentSessionId === session.id
                      ? 'bg-indigo-50 text-indigo-700'
                      : 'text-slate-600 hover:bg-slate-50 hover:text-slate-900'
                  )}
                >
                  <div className="flex-1 min-w-0">
                    <div className="text-sm font-medium truncate">{session.name}</div>
                    <div className="text-xs text-slate-400 truncate">
                      {t('playground.messageCount', { num: session.messages.length })}
                    </div>
                  </div>
                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      deleteSession(session.id);
                    }}
                    className="opacity-0 group-hover:opacity-100 p-1 hover:bg-slate-200 rounded transition-all"
                    title={t('common.delete')}
                  >
                    <Trash2 className="h-3.5 w-3.5 text-slate-400" />
                  </button>
                </div>
              ))
            )}
          </div>
        </Card>
      </div>

      {/* Center: Chat Area */}
      <div className="flex-1 flex flex-col min-w-0">
        <Card className="flex-1 flex flex-col !p-0 overflow-hidden">
          {/* Chat Header */}
          <div className="flex items-center justify-between p-4 border-b border-slate-200 bg-slate-50">
            <div className="flex items-center gap-4">
              {/* Route Selector */}
              <div className="flex items-center gap-2">
                <label className="text-xs text-slate-500 font-medium">{t('playground.route')}</label>
                <select
                  value={selectedRouteId}
                  onChange={(e) => setSelectedRouteId(e.target.value)}
                  disabled={routesLoading}
                  className={cn(
                    'px-3 py-1.5 rounded-lg border border-slate-200 bg-white',
                    'text-sm text-slate-900',
                    'focus:outline-none focus:ring-1 focus:ring-indigo-500 focus:border-indigo-500'
                  )}
                >
                  <option value="">{t('playground.selectRoutePlaceholder')}</option>
                  {routes.map((route: Route) => (
                    <option key={route.id} value={route.id}>
                      {route.name} {route.primary_model ? `(${route.primary_model})` : ''}
                    </option>
                  ))}
                </select>
              </div>

              {/* API Key Selector */}
              <div className="flex items-center gap-2">
                <label className="text-xs text-slate-500 font-medium">{t('playground.apiKey')}</label>
                <select
                  value={selectedApiKeyId}
                  onChange={(e) => {
                    setSelectedApiKeyId(e.target.value);
                  }}
                  disabled={apiKeysLoading}
                  className={cn(
                    'px-3 py-1.5 rounded-lg border border-slate-200 bg-white',
                    'text-sm text-slate-900',
                    'focus:outline-none focus:ring-1 focus:ring-indigo-500 focus:border-indigo-500'
                  )}
                >
                  <option value="">{t('playground.selectKeyPlaceholder')}</option>
                  {apiKeys.map((key: ApiKey) => (
                    <option key={key.id} value={key.id}>
                      {key.name || key.key_prefix}
                    </option>
                  ))}
                </select>
              </div>

              {/* API Key Input */}
              <div className="flex items-center gap-2">
                <input
                  type="password"
                  value={selectedApiKeySecret}
                  onChange={(e) => setSelectedApiKeySecret(e.target.value)}
                  placeholder={t('playground.apiKeySecretPlaceholder')}
                  className={cn(
                    'w-48 px-3 py-1.5 rounded-lg border border-slate-200 bg-white',
                    'text-sm text-slate-900 placeholder-slate-400',
                    'focus:outline-none focus:ring-1 focus:ring-indigo-500 focus:border-indigo-500'
                  )}
                />
                <p className="mt-1 text-xs text-slate-400">
                  {t('playground.apiKeySecretHint')}
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2">
              <button
                onClick={() => setShowSettings(!showSettings)}
                className={cn(
                  'p-2 rounded-lg transition-all',
                  showSettings ? 'bg-indigo-100 text-indigo-600' : 'text-slate-400 hover:bg-slate-100 hover:text-slate-600'
                )}
              >
                <Settings2 className="h-4 w-4" />
              </button>
              <button
                onClick={clearMessages}
                disabled={messages.length === 0}
                className="p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 rounded-lg transition-all disabled:opacity-50"
                title={t('playground.clearMessages')}
              >
                <RotateCcw className="h-4 w-4" />
              </button>
              <button
                onClick={exportConversation}
                disabled={messages.length === 0}
                className="p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 rounded-lg transition-all disabled:opacity-50"
                title={t('playground.exportConversation')}
              >
                <Download className="h-4 w-4" />
              </button>
            </div>
          </div>

          {/* Settings Panel */}
          {showSettings && (
            <div className="p-4 border-b border-slate-200 bg-slate-50 space-y-4">
              <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
                {/* System Prompt */}
                <div className="col-span-2">
                  <label className="block text-xs text-slate-500 mb-1">{t('playground.systemPrompt')}</label>
                  <textarea
                    value={systemPrompt}
                    onChange={(e) => setSystemPrompt(e.target.value)}
                    rows={2}
                    placeholder={t('playground.systemPromptDefault')}
                    className={cn(
                      'w-full px-3 py-2 rounded-lg border border-slate-200 bg-white',
                      'text-sm text-slate-900 placeholder-slate-400 resize-none',
                      'focus:outline-none focus:ring-1 focus:ring-indigo-500 focus:border-indigo-500'
                    )}
                  />
                </div>

                {/* Temperature */}
                <div>
                  <div className="flex items-center justify-between mb-1">
                    <label className="text-xs text-slate-500">{t('playground.temperature')}</label>
                    <span className="text-xs text-slate-700 bg-slate-100 px-2 py-0.5 rounded">{temperature}</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={2}
                    step={0.1}
                    value={temperature}
                    onChange={(e) => setTemperature(Number(e.target.value))}
                    className="w-full accent-indigo-500"
                  />
                </div>

                {/* Max Tokens */}
                <div>
                  <div className="flex items-center justify-between mb-1">
                    <label className="text-xs text-slate-500">{t('playground.maxTokens')}</label>
                    <span className="text-xs text-slate-700 bg-slate-100 px-2 py-0.5 rounded">{maxTokens}</span>
                  </div>
                  <input
                    type="range"
                    min={1}
                    max={4096}
                    step={1}
                    value={maxTokens}
                    onChange={(e) => setMaxTokens(Number(e.target.value))}
                    className="w-full accent-indigo-500"
                  />
                </div>

                {/* Top P */}
                <div>
                  <div className="flex items-center justify-between mb-1">
                    <label className="text-xs text-slate-500">{t('playground.topP')}</label>
                    <span className="text-xs text-slate-700 bg-slate-100 px-2 py-0.5 rounded">{topP}</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={1}
                    step={0.05}
                    value={topP}
                    onChange={(e) => setTopP(Number(e.target.value))}
                    className="w-full accent-indigo-500"
                  />
                </div>

                {/* Stream Toggle */}
                <div>
                  <label className="text-xs text-slate-500 mb-1 block">{t('playground.streaming')}</label>
                  <button
                    onClick={() => setStream(!stream)}
                    className={cn(
                      'w-full px-3 py-2 rounded-lg border text-sm font-medium transition-all',
                      stream
                        ? 'bg-emerald-50 border-emerald-200 text-emerald-700'
                        : 'bg-slate-50 border-slate-200 text-slate-500'
                    )}
                  >
                    {stream ? t('common.enabled') : t('common.disabled')}
                  </button>
                </div>
              </div>
            </div>
          )}

          {/* Messages */}
          <div className="flex-1 overflow-y-auto p-6 space-y-6 bg-white">
            {messages.length === 0 ? (
              <div className="flex flex-col items-center justify-center h-full text-slate-400">
                <Sparkles className="h-12 w-12 mb-4 opacity-50" />
                <p className="text-lg font-medium text-slate-600">{t('playground.startConversation')}</p>
                <p className="text-sm mt-1">{t('playground.startConversationHint')}</p>
              </div>
            ) : (
              messages.map((message) => (
                <div
                  key={message.id}
                  className={cn(
                    'flex gap-4',
                    message.role === 'user' ? 'flex-row-reverse' : ''
                  )}
                >
                  {/* Avatar */}
                  <div
                    className={cn(
                      'w-10 h-10 rounded-xl flex items-center justify-center shrink-0',
                      message.role === 'user'
                        ? 'bg-indigo-100 text-indigo-600'
                        : message.error
                        ? 'bg-red-100 text-red-600'
                        : 'bg-emerald-100 text-emerald-600'
                    )}
                  >
                    {message.role === 'user' ? (
                      <User className="h-5 w-5" />
                    ) : message.error ? (
                      <AlertCircle className="h-5 w-5" />
                    ) : (
                      <Sparkles className="h-5 w-5" />
                    )}
                  </div>

                  {/* Message Content */}
                  <div className={cn('flex-1 max-w-[80%]', message.role === 'user' ? 'text-right' : '')}>
                    <div
                      className={cn(
                        'inline-block p-4 rounded-2xl text-sm leading-relaxed',
                        message.role === 'user'
                          ? 'bg-indigo-600 text-white rounded-tr-sm'
                          : message.error
                          ? 'bg-red-50 border border-red-200 text-red-700 rounded-tl-sm'
                          : 'bg-slate-100 border border-slate-200 text-slate-700 rounded-tl-sm'
                      )}
                    >
                      {message.error ? (
                        <div className="flex items-center gap-2">
                          <AlertCircle className="h-4 w-4" />
                          {message.error}
                        </div>
                      ) : (
                        <>
                          <div className="whitespace-pre-wrap">{message.content}</div>
                          {message.isStreaming && (
                            <span className="inline-block w-2 h-4 bg-indigo-400 animate-pulse ml-1" />
                          )}
                        </>
                      )}
                    </div>

                    {/* Metrics & Actions */}
                    {message.role === 'assistant' && message.metrics && !message.error && (
                      <div className="flex items-center gap-4 mt-2 text-xs text-slate-400">
                        {/* Metrics */}
                        <div className="flex items-center gap-3">
                          <span className="flex items-center gap-1">
                            <Clock className="h-3 w-3" />
                            {message.metrics.latency_ms}ms
                          </span>
                          <span className="flex items-center gap-1">
                            <Zap className="h-3 w-3" />
                            {message.metrics.tokens_in + message.metrics.tokens_out} {t('playground.tokensUnit')}
                          </span>
                          {message.metrics.model && (
                            <span className="bg-slate-100 px-1.5 py-0.5 rounded text-slate-500">
                              {message.metrics.model}
                            </span>
                          )}
                        </div>

                        {/* Copy button */}
                        <button
                          onClick={() => handleCopy(message.content, message.id)}
                          className="p-1 hover:bg-slate-100 rounded transition-colors"
                        >
                          {copiedId === message.id ? (
                            <Check className="h-3 w-3 text-emerald-500" />
                          ) : (
                            <Copy className="h-3 w-3" />
                          )}
                        </button>
                      </div>
                    )}
                  </div>
                </div>
              ))
            )}
            <div ref={messagesEndRef} />
          </div>

          {/* Input Area */}
          <div className="p-4 border-t border-slate-200 bg-slate-50">
            <div className="relative">
              <textarea
                ref={inputRef}
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                onKeyDown={handleKeyDown}
                placeholder={t('playground.typeMessagePlaceholder')}
                rows={1}
                disabled={isLoading}
                className={cn(
                  'w-full px-4 py-3 pr-14 rounded-xl border border-slate-200 bg-white',
                  'text-slate-900 placeholder-slate-400 resize-none',
                  'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500',
                  'disabled:opacity-50'
                )}
                style={{ minHeight: '48px', maxHeight: '200px' }}
                onInput={(e) => {
                  const target = e.target as HTMLTextAreaElement;
                  target.style.height = 'auto';
                  target.style.height = Math.min(target.scrollHeight, 200) + 'px';
                }}
              />
              <button
                onClick={handleSend}
                disabled={isLoading || !prompt.trim()}
                className={cn(
                  'absolute right-3 top-1/2 -translate-y-1/2 p-2 rounded-lg',
                  'bg-indigo-600 text-white shadow-sm',
                  'hover:bg-indigo-700 transition-all',
                  'disabled:opacity-50 disabled:cursor-not-allowed'
                )}
                title={t('common.send')}
              >
                {isLoading ? (
                  <Loader2 className="h-4 w-4 animate-spin" />
                ) : (
                  <Send className="h-4 w-4" />
                )}
              </button>
            </div>
          </div>
        </Card>
      </div>

      {/* Right: Session Stats */}
      {currentSession && messages.length > 0 && (
        <div className="w-64">
          <Card className="!p-4 space-y-4">
            <h3 className="text-sm font-bold text-slate-900">{t('playground.sessionStats')}</h3>

            {/* Summary */}
            {(() => {
              const assistantMessages = messages.filter(m => m.role === 'assistant' && m.metrics);
              const totalLatency = assistantMessages.reduce((sum, m) => sum + (m.metrics?.latency_ms || 0), 0);
              const totalTokensIn = assistantMessages.reduce((sum, m) => sum + (m.metrics?.tokens_in || 0), 0);
              const totalTokensOut = assistantMessages.reduce((sum, m) => sum + (m.metrics?.tokens_out || 0), 0);
              const avgLatency = assistantMessages.length > 0 ? Math.round(totalLatency / assistantMessages.length) : 0;

              return (
                <div className="space-y-3">
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-slate-500">{t('playground.messages')}</span>
                    <span className="text-sm font-bold text-slate-900">{messages.length}</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-slate-500 flex items-center gap-1">
                      <Clock className="h-3 w-3" />
                      {t('playground.avgLatency')}
                    </span>
                    <span className="text-sm font-bold text-slate-900">{avgLatency}ms</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-slate-500 flex items-center gap-1">
                      <Zap className="h-3 w-3" />
                      {t('playground.inputTokens')}
                    </span>
                    <span className="text-sm font-bold text-slate-900">{totalTokensIn.toLocaleString()}</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-slate-500 flex items-center gap-1">
                      <Zap className="h-3 w-3" />
                      {t('playground.outputTokens')}
                    </span>
                    <span className="text-sm font-bold text-slate-900">{totalTokensOut.toLocaleString()}</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className="text-xs text-slate-500 flex items-center gap-1">
                      <Zap className="h-3 w-3" />
                      {t('playground.totalTokens')}
                    </span>
                    <span className="text-sm font-bold text-indigo-600">{(totalTokensIn + totalTokensOut).toLocaleString()}</span>
                  </div>
                </div>
              );
            })()}

            {/* Last response */}
            {(() => {
              const lastAssistant = [...messages].reverse().find(m => m.role === 'assistant' && m.metrics);
              if (!lastAssistant?.metrics) return null;

              return (
                <div className="pt-4 border-t border-slate-200 space-y-2">
                  <h4 className="text-xs font-medium text-slate-500">{t('playground.lastResponse')}</h4>
                  <div className="grid grid-cols-2 gap-2">
                    <div className="bg-slate-50 rounded-lg p-2 text-center border border-slate-100">
                      <div className="text-lg font-bold text-slate-900">{lastAssistant.metrics.latency_ms}</div>
                      <div className="text-[10px] text-slate-400">{t('playground.msUnit')}</div>
                    </div>
                    <div className="bg-slate-50 rounded-lg p-2 text-center border border-slate-100">
                      <div className="text-lg font-bold text-slate-900">
                        {lastAssistant.metrics.tokens_in + lastAssistant.metrics.tokens_out}
                      </div>
                      <div className="text-[10px] text-slate-400">{t('playground.tokensUnit')}</div>
                    </div>
                  </div>
                  {lastAssistant.metrics.model && (
                    <div className="text-xs text-slate-500 text-center">
                      {t('playground.model')}: <span className="text-slate-700">{lastAssistant.metrics.model}</span>
                    </div>
                  )}
                </div>
              );
            })()}
          </Card>
        </div>
      )}
    </div>
  );
}
