import { useState, useEffect, useRef, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useQueryClient } from '@tanstack/react-query';
import toast from 'react-hot-toast';
import {
  Clock,
  Zap,
  Settings2,
  Trash2,
  Copy,
  Check,
  AlertCircle,
  User,
  RotateCcw,
  Download,
  Plus,
  Square,
  RefreshCw,
  MessageSquare,
  ChevronDown,
  Bot,
  ArrowUp,
  Sparkles,
} from 'lucide-react';
import { cn, copyToClipboard } from '@/lib/utils';
import { MarkdownRenderer } from '@/components/ui/MarkdownRenderer';
import { routesApi, Route, playgroundSessionsApi } from '@/api/console';
import { useAuthStore } from '@/stores/auth';

// Console API URL (playground proxy)
const CONSOLE_API_URL =
  window.__CONFIG__?.CONSOLE_API_URL ||
  import.meta.env.VITE_CONSOLE_API_URL ||
  '/api/admin';

// Types
interface ChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  timestamp: Date;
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

const generateId = () => `msg_${Date.now()}_${Math.random().toString(36).slice(2, 9)}`;

// ----- Suggested Prompt Card -----
function SuggestCard({
  text,
  icon: Icon,
  onClick,
}: {
  text: string;
  icon: React.ElementType;
  onClick: () => void;
}) {
  return (
    <button
      onClick={onClick}
      className={cn(
        'group flex items-start gap-3 p-4 rounded-xl border border-slate-200 bg-white',
        'text-left text-sm text-slate-600 leading-relaxed',
        'hover:border-indigo-300 hover:bg-indigo-50/50 hover:text-slate-900',
        'transition-all duration-200'
      )}
    >
      <Icon className="h-4 w-4 mt-0.5 text-slate-400 group-hover:text-indigo-500 transition-colors shrink-0" />
      <span>{text}</span>
    </button>
  );
}

// ===== Main Component =====
export function RealRequestPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();

  // ---- Session list from API ----
  const { data: sessionListData } = useQuery({
    queryKey: ['playground-sessions'],
    queryFn: () => playgroundSessionsApi.list({ per_page: 100 }),
    staleTime: 30_000,
  });
  const sessionList = sessionListData?.data || [];

  // ---- Current session + messages ----
  const [currentSessionId, setCurrentSessionId] = useState<string | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const messagesRef = useRef<ChatMessage[]>([]);

  // Load full session (with messages) when selected
  const { data: fullSessionData } = useQuery({
    queryKey: ['playground-session', currentSessionId],
    queryFn: () => playgroundSessionsApi.get(currentSessionId!),
    enabled: !!currentSessionId,
    staleTime: 60_000,
  });

  // ---- Other state ----
  const [selectedRouteName, setSelectedRouteName] = useState<string>('');
  const [prompt, setPrompt] = useState('');
  const [systemPrompt, setSystemPrompt] = useState('');
  const [showSettings, setShowSettings] = useState(false);
  const [isLoading, setIsLoading] = useState(false);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Model parameters
  const [temperature, setTemperature] = useState(0.7);
  const [maxTokens, setMaxTokens] = useState(4096);
  const [topP, setTopP] = useState(1);
  const [stream, setStream] = useState(true);

  const messagesEndRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const copyTimeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const abortControllerRef = useRef<AbortController | null>(null);
  const currentSessionIdRef = useRef<string | null>(null);
  currentSessionIdRef.current = currentSessionId;

  // Clean up on unmount
  useEffect(() => {
    return () => {
      if (copyTimeoutRef.current) clearTimeout(copyTimeoutRef.current);
      if (abortControllerRef.current) abortControllerRef.current.abort();
    };
  }, []);

  // Auto-select first session when list loads
  useEffect(() => {
    if (!currentSessionId && sessionList.length > 0) {
      setCurrentSessionId(sessionList[0].id);
    }
  }, [sessionList, currentSessionId]);

  // Populate messages when full session loads
  useEffect(() => {
    if (fullSessionData) {
      const loaded = (fullSessionData.messages as any[]).map((m: any) => ({
        ...m,
        timestamp: new Date(m.timestamp),
      }));
      setMessages(loaded);
      messagesRef.current = loaded;
      if (fullSessionData.route_name) {
        setSelectedRouteName(fullSessionData.route_name);
      }
    }
  }, [fullSessionData]);

  // Fetch routes
  const { data: routesData, isLoading: routesLoading } = useQuery({
    queryKey: ['routes'],
    queryFn: () => routesApi.list({ per_page: 100, enabled: true }),
  });
  const routes = routesData?.data || [];

  // Auto-scroll
  useEffect(() => {
    messagesEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages]);

  // ----- Save helpers -----
  const saveMessages = useCallback((sessionId: string, msgs: ChatMessage[]) => {
    playgroundSessionsApi.update(sessionId, { messages: msgs as unknown[] }).catch(() => {});
  }, []);

  // ----- Session management -----
  const createNewSession = useCallback(async (): Promise<string | null> => {
    try {
      const session = await playgroundSessionsApi.create({
        name: t('playground.chatSessionName', { num: (sessionListData?.total || 0) + 1 }),
        route_name: selectedRouteName || undefined,
      });
      queryClient.invalidateQueries({ queryKey: ['playground-sessions'] });
      setCurrentSessionId(session.id);
      setMessages([]);
      messagesRef.current = [];
      return session.id;
    } catch {
      toast.error(t('playground.sessionCreateError', 'Failed to create session'));
      return null;
    }
  }, [selectedRouteName, sessionListData?.total, t, queryClient]);

  const deleteSession = useCallback(async (id: string) => {
    try {
      await playgroundSessionsApi.delete(id);
      queryClient.invalidateQueries({ queryKey: ['playground-sessions'] });
      if (currentSessionId === id) {
        setCurrentSessionId(null);
        setMessages([]);
        messagesRef.current = [];
      }
    } catch {
      toast.error(t('playground.sessionDeleteError', 'Failed to delete session'));
    }
  }, [currentSessionId, queryClient, t]);

  const switchSession = useCallback((sessionId: string) => {
    if (sessionId === currentSessionId) return;
    // Flush pending messages for current session
    const currentId = currentSessionIdRef.current;
    if (currentId && messagesRef.current.length > 0 && !messagesRef.current.some(m => m.isStreaming)) {
      saveMessages(currentId, messagesRef.current);
    }
    setCurrentSessionId(sessionId);
    setMessages([]);
    messagesRef.current = [];
    // Invalidate so the full session query re-fetches fresh data
    queryClient.invalidateQueries({ queryKey: ['playground-session', sessionId] });
  }, [currentSessionId, saveMessages, queryClient]);

  const clearMessages = useCallback(() => {
    if (!currentSessionId) return;
    setMessages([]);
    messagesRef.current = [];
    saveMessages(currentSessionId, []);
  }, [currentSessionId, saveMessages]);

  // ----- Message helpers -----
  const handleCopy = async (content: string, id: string) => {
    const success = await copyToClipboard(content);
    if (success) {
      setCopiedId(id);
      if (copyTimeoutRef.current) clearTimeout(copyTimeoutRef.current);
      copyTimeoutRef.current = setTimeout(() => setCopiedId(null), 2000);
    }
  };

  const addMessage = useCallback((message: ChatMessage) => {
    setMessages(prev => {
      const next = [...prev, message];
      messagesRef.current = next;
      return next;
    });
  }, []);

  const updateLastMessage = useCallback((update: Partial<ChatMessage>) => {
    setMessages(prev => {
      const msgs = [...prev];
      if (msgs.length > 0) {
        msgs[msgs.length - 1] = { ...msgs[msgs.length - 1], ...update };
      }
      messagesRef.current = msgs;
      return msgs;
    });
  }, []);

  // ----- Stop generation -----
  const handleStop = useCallback(() => {
    if (abortControllerRef.current) {
      abortControllerRef.current.abort();
      abortControllerRef.current = null;
    }
    setIsLoading(false);
    updateLastMessage({ isStreaming: false });
    // Save partial response
    const sid = currentSessionIdRef.current;
    if (sid) {
      setTimeout(() => saveMessages(sid, messagesRef.current), 50);
    }
  }, [updateLastMessage, saveMessages]);

  // ----- Send message -----
  const handleSend = async (overridePrompt?: string) => {
    const messageText = (overridePrompt || prompt).trim();
    if (!messageText) {
      toast.error(t('playground.enterMessage'));
      return;
    }
    if (!selectedRouteName) {
      toast.error(t('playground.selectRouteError'));
      return;
    }

    // Create session if needed
    let activeSessionId = currentSessionId;
    if (!activeSessionId) {
      activeSessionId = await createNewSession();
      if (!activeSessionId) return;
    }

    const userMessage: ChatMessage = {
      id: generateId(),
      role: 'user',
      content: messageText,
      timestamp: new Date(),
    };

    addMessage(userMessage);
    setPrompt('');
    // Reset textarea height
    if (inputRef.current) {
      inputRef.current.style.height = 'auto';
    }
    setIsLoading(true);

    // Build messages array
    const chatMessages: { role: string; content: string }[] = [];
    if (systemPrompt) {
      chatMessages.push({ role: 'system', content: systemPrompt });
    }
    messages.forEach(m => {
      if (m.role !== 'system') {
        chatMessages.push({ role: m.role, content: m.content });
      }
    });
    chatMessages.push({ role: 'user', content: userMessage.content });

    const startTime = performance.now();

    if (abortControllerRef.current) abortControllerRef.current.abort();
    const abortController = new AbortController();
    abortControllerRef.current = abortController;

    try {
      if (stream) {
        const assistantMessage: ChatMessage = {
          id: generateId(),
          role: 'assistant',
          content: '',
          timestamp: new Date(),
          isStreaming: true,
        };
        addMessage(assistantMessage);

        const response = await fetch(`${CONSOLE_API_URL}/playground/chat/completions`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${useAuthStore.getState().accessToken}`,
          },
          body: JSON.stringify({
            model: selectedRouteName,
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
                updateLastMessage({ content: fullContent });

                if (parsed.usage) {
                  tokensIn = parsed.usage.prompt_tokens || 0;
                  tokensOut = parsed.usage.completion_tokens || 0;
                }
              } catch {
                // Ignore parse errors
              }
            }
          }
        }

        const latency_ms = Math.round(performance.now() - startTime);
        const finalAssistant: Partial<ChatMessage> = {
          content: fullContent,
          isStreaming: false,
          metrics: { latency_ms, tokens_in: tokensIn, tokens_out: tokensOut, model },
        };
        updateLastMessage(finalAssistant);
        // Ensure ref is up-to-date for save in finally block
        messagesRef.current = messagesRef.current.map((m, i) =>
          i === messagesRef.current.length - 1 ? { ...m, ...finalAssistant } : m
        );
      } else {
        const response = await fetch(`${CONSOLE_API_URL}/playground/chat/completions`, {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
            'Authorization': `Bearer ${useAuthStore.getState().accessToken}`,
          },
          body: JSON.stringify({
            model: selectedRouteName,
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

        addMessage({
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
        });
      }
    } catch (error) {
      if (error instanceof DOMException && error.name === 'AbortError') return;
      const errorMessage = error instanceof Error ? error.message : 'Unknown error';
      const latency_ms = Math.round(performance.now() - startTime);
      addMessage({
        id: generateId(),
        role: 'assistant',
        content: '',
        timestamp: new Date(),
        error: errorMessage,
        metrics: { latency_ms, tokens_in: 0, tokens_out: 0, model: '' },
      });
      toast.error(errorMessage);
    } finally {
      setIsLoading(false);
      inputRef.current?.focus();
      // Persist messages to backend after response completes
      const msgsToSave = [...messagesRef.current];
      if (activeSessionId && msgsToSave.length > 0) {
        setTimeout(() => saveMessages(activeSessionId, msgsToSave), 200);
      }
    }
  };

  // ----- Retry last message -----
  const handleRetry = useCallback(() => {
    if (!currentSessionId || messages.length < 2) return;
    // Find the last user message
    const lastUserMsg = [...messages].reverse().find(m => m.role === 'user');
    if (!lastUserMsg) return;

    // Remove last assistant message
    setMessages(prev => {
      const msgs = prev.filter(m => m.id !== prev[prev.length - 1].id);
      messagesRef.current = msgs;
      return msgs;
    });

    // Re-send the last user message
    setTimeout(() => handleSend(lastUserMsg.content), 100);
  }, [currentSessionId, messages]);

  const handleKeyDown = (e: React.KeyboardEvent) => {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSend();
    }
  };

  const exportConversation = () => {
    if (!currentSessionId || messages.length === 0) return;
    const blob = new Blob(
      [JSON.stringify({ id: currentSessionId, messages, exportedAt: new Date().toISOString() }, null, 2)],
      { type: 'application/json' }
    );
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `conversation-${currentSessionId}.json`;
    a.click();
    URL.revokeObjectURL(url);
  };

  // Suggested prompts for the empty state
  const suggestedPrompts = [
    { text: t('playground.suggestExplainApi'), icon: MessageSquare },
    { text: t('playground.suggestWriteCode'), icon: Sparkles },
    { text: t('playground.suggestCompareModels'), icon: Zap },
    { text: t('playground.suggestSummarize'), icon: Download },
  ];

  // ===== RENDER =====
  return (
    <div className="h-[calc(100vh-12rem)] flex gap-4">
      {/* ===== Left Sidebar: Sessions ===== */}
      <div className="w-60 flex flex-col gap-3 shrink-0">
        <button
          onClick={createNewSession}
          className={cn(
            'flex items-center gap-2 px-4 py-2.5 rounded-xl',
            'text-sm font-medium transition-all',
            'border border-slate-200 bg-white text-slate-700',
            'hover:bg-slate-50 hover:border-slate-300 hover:shadow-sm'
          )}
        >
          <Plus className="h-4 w-4" />
          {t('playground.newChat')}
        </button>

        <div className="flex-1 overflow-y-auto custom-scrollbar space-y-0.5">
          {sessionList.length === 0 ? (
            <div className="text-center py-10 text-slate-400 text-xs">
              {t('playground.noConversations')}
            </div>
          ) : (
            sessionList.map(session => (
              <div
                key={session.id}
                onClick={() => switchSession(session.id)}
                className={cn(
                  'group flex items-center gap-2 px-3 py-2.5 rounded-lg cursor-pointer transition-all',
                  currentSessionId === session.id
                    ? 'bg-slate-100 text-slate-900'
                    : 'text-slate-500 hover:bg-slate-50 hover:text-slate-700'
                )}
              >
                <MessageSquare className="h-3.5 w-3.5 shrink-0 opacity-50" />
                <div className="flex-1 min-w-0">
                  <div className="text-sm truncate">{session.name}</div>
                </div>
                <button
                  onClick={(e) => { e.stopPropagation(); deleteSession(session.id); }}
                  className="opacity-0 group-hover:opacity-100 p-1 hover:bg-slate-200 rounded transition-all"
                  title={t('common.delete')}
                >
                  <Trash2 className="h-3 w-3 text-slate-400" />
                </button>
              </div>
            ))
          )}
        </div>
      </div>

      {/* ===== Main Chat Area ===== */}
      <div className="flex-1 flex flex-col min-w-0 rounded-xl border border-slate-200 bg-white overflow-hidden">
        {/* ----- Header Bar ----- */}
        <div className="flex items-center justify-between h-12 px-4 border-b border-slate-100 bg-white shrink-0">
          <div className="flex items-center gap-3">
            {/* Route selector */}
            <div className="relative">
              <select
                value={selectedRouteName}
                onChange={(e) => setSelectedRouteName(e.target.value)}
                disabled={routesLoading}
                className={cn(
                  'appearance-none pl-3 pr-8 py-1.5 rounded-lg text-sm font-medium',
                  'border border-slate-200 bg-slate-50 text-slate-700',
                  'hover:bg-slate-100 hover:border-slate-300',
                  'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-400',
                  'transition-all cursor-pointer'
                )}
              >
                <option value="">{t('playground.selectRoutePlaceholder')}</option>
                {routes.map((route: Route) => (
                  <option key={route.id} value={route.name}>
                    {route.name} {route.primary_model ? `(${route.primary_model})` : ''}
                  </option>
                ))}
              </select>
              <ChevronDown className="absolute right-2 top-1/2 -translate-y-1/2 h-3.5 w-3.5 text-slate-400 pointer-events-none" />
            </div>

            {/* Settings badge when collapsed */}
            {!showSettings && (temperature !== 0.7 || maxTokens !== 4096 || topP !== 1 || systemPrompt) && (
              <div className="flex items-center gap-1.5 text-xs text-slate-400">
                <span className="bg-slate-100 px-2 py-0.5 rounded-full">T:{temperature}</span>
                {maxTokens !== 4096 && (
                  <span className="bg-slate-100 px-2 py-0.5 rounded-full">{maxTokens}tok</span>
                )}
                {systemPrompt && (
                  <span className="bg-indigo-50 text-indigo-500 px-2 py-0.5 rounded-full">sys</span>
                )}
              </div>
            )}
          </div>

          <div className="flex items-center gap-1">
            <button
              onClick={() => setShowSettings(!showSettings)}
              className={cn(
                'p-1.5 rounded-lg transition-all',
                showSettings
                  ? 'bg-indigo-50 text-indigo-600'
                  : 'text-slate-400 hover:bg-slate-100 hover:text-slate-600'
              )}
              title="Settings"
            >
              <Settings2 className="h-4 w-4" />
            </button>
            <button
              onClick={clearMessages}
              disabled={messages.length === 0}
              className="p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600 rounded-lg transition-all disabled:opacity-30"
              title={t('playground.clearMessages')}
            >
              <RotateCcw className="h-4 w-4" />
            </button>
            <button
              onClick={exportConversation}
              disabled={messages.length === 0}
              className="p-1.5 text-slate-400 hover:bg-slate-100 hover:text-slate-600 rounded-lg transition-all disabled:opacity-30"
              title={t('playground.exportConversation')}
            >
              <Download className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* ----- Settings Panel (collapsible) ----- */}
        {showSettings && (
          <div className="px-4 py-3 border-b border-slate-100 bg-slate-50/50">
            <div className="grid grid-cols-2 md:grid-cols-5 gap-x-4 gap-y-3 max-w-3xl">
              {/* System Prompt */}
              <div className="col-span-2 md:col-span-5">
                <label className="block text-xs text-slate-500 mb-1 font-medium">{t('playground.systemPrompt')}</label>
                <textarea
                  value={systemPrompt}
                  onChange={(e) => setSystemPrompt(e.target.value)}
                  rows={2}
                  placeholder={t('playground.systemPromptDefault')}
                  className={cn(
                    'w-full px-3 py-2 rounded-lg border border-slate-200 bg-white',
                    'text-sm text-slate-700 placeholder-slate-400 resize-none',
                    'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-400'
                  )}
                />
              </div>

              {/* Temperature */}
              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-xs text-slate-500 font-medium">{t('playground.temperature')}</label>
                  <span className="text-xs font-mono text-slate-600 bg-white px-1.5 py-0.5 rounded border border-slate-200">{temperature}</span>
                </div>
                <input type="range" min={0} max={2} step={0.1} value={temperature}
                  onChange={(e) => setTemperature(Number(e.target.value))}
                  className="w-full accent-indigo-500 h-1.5" />
              </div>

              {/* Max Tokens */}
              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-xs text-slate-500 font-medium">{t('playground.maxTokens')}</label>
                  <span className="text-xs font-mono text-slate-600 bg-white px-1.5 py-0.5 rounded border border-slate-200">{maxTokens}</span>
                </div>
                <input type="range" min={1} max={32768} step={1} value={maxTokens}
                  onChange={(e) => setMaxTokens(Number(e.target.value))}
                  className="w-full accent-indigo-500 h-1.5" />
              </div>

              {/* Top P */}
              <div>
                <div className="flex items-center justify-between mb-1">
                  <label className="text-xs text-slate-500 font-medium">{t('playground.topP')}</label>
                  <span className="text-xs font-mono text-slate-600 bg-white px-1.5 py-0.5 rounded border border-slate-200">{topP}</span>
                </div>
                <input type="range" min={0} max={1} step={0.05} value={topP}
                  onChange={(e) => setTopP(Number(e.target.value))}
                  className="w-full accent-indigo-500 h-1.5" />
              </div>

              {/* Stream Toggle */}
              <div>
                <label className="text-xs text-slate-500 font-medium mb-1 block">{t('playground.streaming')}</label>
                <button
                  onClick={() => setStream(!stream)}
                  className={cn(
                    'w-full px-3 py-1.5 rounded-lg border text-xs font-medium transition-all',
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

        {/* ----- Messages Area ----- */}
        <div className="flex-1 overflow-y-auto custom-scrollbar">
          {messages.length === 0 ? (
            /* ===== Empty State ===== */
            <div className="flex flex-col items-center justify-center h-full px-6">
              <div className="max-w-md w-full space-y-8">
                {/* Hero */}
                <div className="text-center space-y-2">
                  <div className="inline-flex items-center justify-center w-14 h-14 rounded-2xl bg-gradient-to-br from-indigo-500 to-violet-500 shadow-lg shadow-indigo-500/20 mb-2">
                    <Bot className="h-7 w-7 text-white" />
                  </div>
                  <h2 className="text-xl font-semibold text-slate-800">
                    {t('playground.startConversation')}
                  </h2>
                  <p className="text-sm text-slate-500">
                    {t('playground.startConversationHint')}
                  </p>
                </div>

                {/* Suggested Prompts */}
                <div className="grid grid-cols-2 gap-2">
                  {suggestedPrompts.map((sp, i) => (
                    <SuggestCard
                      key={i}
                      text={sp.text}
                      icon={sp.icon}
                      onClick={() => {
                        setPrompt(sp.text);
                        inputRef.current?.focus();
                      }}
                    />
                  ))}
                </div>
              </div>
            </div>
          ) : (
            /* ===== Message List ===== */
            <div className="pb-4">
              {messages.map((message, idx) => (
                <div
                  key={message.id}
                  className={cn(
                    'group animate-message-in',
                    message.role === 'user'
                      ? 'bg-white'
                      : message.error
                      ? 'bg-red-50/30'
                      : 'bg-slate-50/50'
                  )}
                >
                  <div className="max-w-3xl mx-auto px-4 py-5">
                    <div className="flex gap-3">
                      {/* Avatar */}
                      <div
                        className={cn(
                          'w-7 h-7 rounded-lg flex items-center justify-center shrink-0 mt-0.5',
                          message.role === 'user'
                            ? 'bg-indigo-600 text-white'
                            : message.error
                            ? 'bg-red-100 text-red-600'
                            : 'bg-gradient-to-br from-indigo-500 to-violet-500 text-white'
                        )}
                      >
                        {message.role === 'user' ? (
                          <User className="h-3.5 w-3.5" />
                        ) : message.error ? (
                          <AlertCircle className="h-3.5 w-3.5" />
                        ) : (
                          <Bot className="h-3.5 w-3.5" />
                        )}
                      </div>

                      {/* Content */}
                      <div className="flex-1 min-w-0">
                        {/* Role label */}
                        <div className="text-xs font-medium text-slate-500 mb-1.5">
                          {message.role === 'user' ? t('playground.roleYou') : t('playground.roleAssistant')}
                        </div>

                        {/* Message body */}
                        {message.error ? (
                          <div className="flex items-start gap-2 text-sm text-red-600 bg-red-50 border border-red-200 rounded-lg p-3">
                            <AlertCircle className="h-4 w-4 mt-0.5 shrink-0" />
                            <span>{message.error}</span>
                          </div>
                        ) : message.role === 'user' ? (
                          <div className="text-[15px] leading-7 text-slate-800 whitespace-pre-wrap">
                            {message.content}
                          </div>
                        ) : message.isStreaming && !message.content ? (
                          // Skeleton loading before first token
                          <div className="space-y-2.5">
                            <div className="h-4 bg-slate-200 rounded animate-skeleton-wave w-3/4" />
                            <div className="h-4 bg-slate-200 rounded animate-skeleton-wave w-1/2" />
                            <div className="h-4 bg-slate-200 rounded animate-skeleton-wave w-2/3" />
                          </div>
                        ) : (
                          <div className="text-[15px] leading-7 text-slate-700">
                            <MarkdownRenderer
                              content={message.content}
                              isStreaming={message.isStreaming}
                            />
                          </div>
                        )}

                        {/* Action bar + Metrics (assistant only, not streaming) */}
                        {message.role === 'assistant' && !message.isStreaming && !message.error && message.content && (
                          <div className="flex items-center gap-1 mt-3 -ml-1.5 opacity-0 group-hover:opacity-100 transition-opacity duration-200">
                            {/* Copy */}
                            <button
                              onClick={() => handleCopy(message.content, message.id)}
                              className="flex items-center gap-1 px-2 py-1 rounded-md text-xs text-slate-400 hover:text-slate-600 hover:bg-slate-100 transition-colors"
                            >
                              {copiedId === message.id ? (
                                <Check className="h-3.5 w-3.5 text-emerald-500" />
                              ) : (
                                <Copy className="h-3.5 w-3.5" />
                              )}
                            </button>

                            {/* Retry (last assistant message only) */}
                            {idx === messages.length - 1 && (
                              <button
                                onClick={handleRetry}
                                className="flex items-center gap-1 px-2 py-1 rounded-md text-xs text-slate-400 hover:text-slate-600 hover:bg-slate-100 transition-colors"
                              >
                                <RefreshCw className="h-3.5 w-3.5" />
                              </button>
                            )}

                            {/* Metrics */}
                            {message.metrics && (
                              <div className="flex items-center gap-2 ml-2 text-xs text-slate-400">
                                <span className="flex items-center gap-1">
                                  <Clock className="h-3 w-3" />
                                  {message.metrics.latency_ms}ms
                                </span>
                                <span className="flex items-center gap-1">
                                  <Zap className="h-3 w-3" />
                                  {message.metrics.tokens_in + message.metrics.tokens_out} {t('playground.tokensUnit')}
                                </span>
                                {message.metrics.model && (
                                  <span className="bg-slate-100 px-1.5 py-0.5 rounded text-slate-500 text-[11px]">
                                    {message.metrics.model}
                                  </span>
                                )}
                              </div>
                            )}
                          </div>
                        )}
                      </div>
                    </div>
                  </div>
                </div>
              ))}
              <div ref={messagesEndRef} />
            </div>
          )}
        </div>

        {/* ----- Input Area ----- */}
        <div className="px-4 pb-4 pt-2 shrink-0">
          <div className="max-w-3xl mx-auto">
            <div className={cn(
              'relative rounded-xl border bg-white shadow-sm',
              'border-slate-200 focus-within:border-indigo-400 focus-within:shadow-md focus-within:shadow-indigo-500/5',
              'transition-all duration-200'
            )}>
              <textarea
                ref={inputRef}
                value={prompt}
                onChange={(e) => setPrompt(e.target.value)}
                onKeyDown={handleKeyDown}
                placeholder={t('playground.typeMessagePlaceholder')}
                rows={1}
                disabled={isLoading}
                className={cn(
                  'w-full px-4 pt-3 pb-3 pr-14 rounded-xl bg-transparent',
                  'text-[15px] text-slate-800 placeholder-slate-400 resize-none',
                  'focus:outline-none',
                  'disabled:opacity-50'
                )}
                style={{ minHeight: '48px', maxHeight: '200px' }}
                onInput={(e) => {
                  const target = e.target as HTMLTextAreaElement;
                  target.style.height = 'auto';
                  target.style.height = Math.min(target.scrollHeight, 200) + 'px';
                }}
              />
              {/* Send / Stop button */}
              <div className="absolute right-2 bottom-2">
                {isLoading ? (
                  <button
                    onClick={handleStop}
                    className={cn(
                      'p-2 rounded-lg transition-all',
                      'bg-slate-900 text-white hover:bg-slate-700',
                    )}
                    title={t('playground.stopGenerating')}
                  >
                    <Square className="h-4 w-4" fill="currentColor" />
                  </button>
                ) : (
                  <button
                    onClick={() => handleSend()}
                    disabled={!prompt.trim() || !selectedRouteName}
                    className={cn(
                      'p-2 rounded-lg transition-all',
                      prompt.trim() && selectedRouteName
                        ? 'bg-slate-900 text-white hover:bg-slate-700'
                        : 'bg-slate-100 text-slate-400 cursor-not-allowed'
                    )}
                    title={t('common.send')}
                  >
                    <ArrowUp className="h-4 w-4" strokeWidth={2.5} />
                  </button>
                )}
              </div>
            </div>
            <p className="text-[11px] text-slate-400 text-center mt-2">
              {t('playground.inputHint')}
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
