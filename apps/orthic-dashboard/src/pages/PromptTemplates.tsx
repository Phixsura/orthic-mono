import { useState, useEffect, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import {
  Plus,
  Search,
  Tag,
  FileCode,
  Trash2,
  CheckCircle,
  Copy,
  Play,
  X,
} from 'lucide-react';
import {
  promptTemplatesApi,
  type PromptTemplate,
  type PromptTemplateSummary,
} from '@/api/console';

// ============================================================
// Mode config
// ============================================================

const MODE_OPTIONS = [
  { value: 'prepend', labelKey: 'prompts.modes.prepend', descKey: 'prompts.modes.prependDesc' },
  { value: 'append', labelKey: 'prompts.modes.append', descKey: 'prompts.modes.appendDesc' },
  { value: 'replace', labelKey: 'prompts.modes.replace', descKey: 'prompts.modes.replaceDesc' },
  { value: 'system', labelKey: 'prompts.modes.system', descKey: 'prompts.modes.systemDesc' },
] as const;

// ============================================================
// Editor Panel
// ============================================================

function TemplateEditor({
  template,
  onSave,
  onCancel,
  saving,
}: {
  template: PromptTemplate | null;
  onSave: (data: {
    name: string;
    template: string;
    description?: string;
    mode: string;
    tags: string[];
    variables_schema?: Record<string, unknown>;
  }) => void;
  onCancel: () => void;
  saving: boolean;
}) {
  const { t } = useTranslation();
  const [name, setName] = useState(template?.name ?? '');
  const [description, setDescription] = useState(template?.description ?? '');
  const [content, setContent] = useState(template?.template ?? '');
  const [mode, setMode] = useState(template?.mode ?? 'prepend');
  const [tagInput, setTagInput] = useState('');
  const [tags, setTags] = useState<string[]>(template?.tags ?? []);
  const [testVars, setTestVars] = useState('{}');
  const [testResult, setTestResult] = useState('');
  const [testing, setTesting] = useState(false);

  useEffect(() => {
    setName(template?.name ?? '');
    setDescription(template?.description ?? '');
    setContent(template?.template ?? '');
    setMode(template?.mode ?? 'prepend');
    setTags(template?.tags ?? []);
    setTestResult('');
  }, [template]);

  const addTag = () => {
    const t = tagInput.trim();
    if (t && !tags.includes(t)) {
      setTags([...tags, t]);
    }
    setTagInput('');
  };

  const removeTag = (tag: string) => {
    setTags(tags.filter((t) => t !== tag));
  };

  const handleTest = async () => {
    if (!template?.id) return;
    setTesting(true);
    try {
      const vars = JSON.parse(testVars);
      const rendered = await promptTemplatesApi.test(template.id, vars);
      setTestResult(rendered);
    } catch (e) {
      setTestResult(`Error: ${e instanceof Error ? e.message : 'Invalid JSON'}`);
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="flex flex-col h-full">
      <div className="flex items-center justify-between border-b border-slate-200 dark:border-slate-700 px-6 py-4">
        <h3 className="text-lg font-semibold text-slate-900 dark:text-slate-100">
          {template?.id ? t('prompts.editTemplate', 'Edit Template') : t('prompts.newTemplate', 'New Template')}
        </h3>
        <div className="flex items-center gap-2">
          <button
            onClick={onCancel}
            className="px-3 py-1.5 text-sm text-slate-600 dark:text-slate-400 hover:bg-slate-100 dark:hover:bg-slate-700 rounded-lg"
          >
            {t('common.cancel')}
          </button>
          <button
            onClick={() => onSave({ name, template: content, description: description || undefined, mode, tags })}
            disabled={saving || !name.trim() || !content.trim()}
            className="px-4 py-1.5 text-sm bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 disabled:opacity-50"
          >
            {saving ? t('common.loading') : t('common.save')}
          </button>
        </div>
      </div>

      <div className="flex-1 overflow-y-auto p-6 space-y-5">
        {/* Name */}
        <div>
          <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
            {t('prompts.name', 'Name')} *
          </label>
          <input
            type="text"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder={t('prompts.namePlaceholder', 'e.g., Customer Support Agent')}
            className="w-full px-3 py-2 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm"
          />
        </div>

        {/* Description */}
        <div>
          <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
            {t('prompts.description', 'Description')}
          </label>
          <input
            type="text"
            value={description}
            onChange={(e) => setDescription(e.target.value)}
            placeholder={t('prompts.descriptionPlaceholder', 'Brief description of what this template does')}
            className="w-full px-3 py-2 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm"
          />
        </div>

        {/* Mode */}
        <div>
          <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
            {t('prompts.mode', 'Mode')}
          </label>
          <div className="grid grid-cols-4 gap-2">
            {MODE_OPTIONS.map((opt) => (
              <button
                key={opt.value}
                onClick={() => setMode(opt.value)}
                className={`px-3 py-2 text-sm rounded-lg border transition-colors ${
                  mode === opt.value
                    ? 'border-indigo-500 bg-indigo-50 dark:bg-indigo-900/30 text-indigo-700 dark:text-indigo-300'
                    : 'border-slate-200 dark:border-slate-600 text-slate-600 dark:text-slate-400 hover:bg-slate-50 dark:hover:bg-slate-700'
                }`}
              >
                <div className="font-medium">{t(opt.labelKey)}</div>
                <div className="text-xs opacity-75">{t(opt.descKey)}</div>
              </button>
            ))}
          </div>
        </div>

        {/* Template content */}
        <div>
          <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
            {t('prompts.template', 'Template')} *
          </label>
          <p className="text-xs text-slate-500 dark:text-slate-400 mb-2">
            {t('prompts.templateHint', 'Use {{variable_name}} for dynamic variables')}
          </p>
          <textarea
            value={content}
            onChange={(e) => setContent(e.target.value)}
            rows={12}
            className="w-full px-3 py-2 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm font-mono"
            placeholder={t('prompts.templatePlaceholder', 'You are a helpful {{role}} assistant...')}
          />
        </div>

        {/* Tags */}
        <div>
          <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
            {t('prompts.tags', 'Tags')}
          </label>
          <div className="flex flex-wrap gap-1.5 mb-2">
            {tags.map((tag) => (
              <span
                key={tag}
                className="inline-flex items-center gap-1 px-2 py-0.5 bg-slate-100 dark:bg-slate-700 text-slate-700 dark:text-slate-300 text-xs rounded-full"
              >
                {tag}
                <button onClick={() => removeTag(tag)} className="hover:text-red-500">
                  <X className="w-3 h-3" />
                </button>
              </span>
            ))}
          </div>
          <div className="flex gap-2">
            <input
              type="text"
              value={tagInput}
              onChange={(e) => setTagInput(e.target.value)}
              onKeyDown={(e) => e.key === 'Enter' && (e.preventDefault(), addTag())}
              placeholder={t('prompts.addTag', 'Add tag...')}
              className="flex-1 px-3 py-1.5 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm"
            />
            <button
              onClick={addTag}
              className="px-3 py-1.5 text-sm bg-slate-100 dark:bg-slate-700 rounded-lg hover:bg-slate-200 dark:hover:bg-slate-600"
            >
              {t('common.add')}
            </button>
          </div>
        </div>

        {/* Test (only when editing existing template) */}
        {template?.id && (
          <div className="border-t border-slate-200 dark:border-slate-700 pt-5">
            <label className="block text-sm font-medium text-slate-700 dark:text-slate-300 mb-1">
              {t('prompts.testVariables', 'Test Variables (JSON)')}
            </label>
            <textarea
              value={testVars}
              onChange={(e) => setTestVars(e.target.value)}
              rows={3}
              className="w-full px-3 py-2 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm font-mono mb-2"
            />
            <button
              onClick={handleTest}
              disabled={testing}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 text-sm bg-emerald-600 text-white rounded-lg hover:bg-emerald-700 disabled:opacity-50"
            >
              <Play className="w-3.5 h-3.5" />
              {testing ? t('common.loading') : t('prompts.testRender', 'Test Render')}
            </button>
            {testResult && (
              <pre className="mt-3 p-3 bg-slate-50 dark:bg-slate-800 border border-slate-200 dark:border-slate-600 rounded-lg text-sm whitespace-pre-wrap">
                {testResult}
              </pre>
            )}
          </div>
        )}
      </div>
    </div>
  );
}

// ============================================================
// Main Page
// ============================================================

export function PromptTemplatesPage() {
  const { t } = useTranslation();
  const [templates, setTemplates] = useState<PromptTemplateSummary[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [search, setSearch] = useState('');
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [availableTags, setAvailableTags] = useState<string[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [selectedTemplate, setSelectedTemplate] = useState<PromptTemplate | null>(null);
  const [isCreating, setIsCreating] = useState(false);
  const [saving, setSaving] = useState(false);
  const [total, setTotal] = useState(0);
  const [page, setPage] = useState(1);
  const perPage = 20;

  const fetchTemplates = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const [result, tags] = await Promise.all([
        promptTemplatesApi.list({
          page,
          per_page: perPage,
          search: search || undefined,
          tag: selectedTag || undefined,
        }),
        promptTemplatesApi.listTags(),
      ]);
      setTemplates(result.data);
      setTotal(result.total);
      setAvailableTags(tags);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load templates');
    } finally {
      setLoading(false);
    }
  }, [page, search, selectedTag]);

  useEffect(() => {
    fetchTemplates();
  }, [fetchTemplates]);

  const handleSelect = async (id: string) => {
    setSelectedId(id);
    setIsCreating(false);
    try {
      const tmpl = await promptTemplatesApi.get(id);
      setSelectedTemplate(tmpl);
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to load template');
    }
  };

  const handleCreate = () => {
    setSelectedId(null);
    setSelectedTemplate(null);
    setIsCreating(true);
  };

  const handleSave = async (data: {
    name: string;
    template: string;
    description?: string;
    mode: string;
    tags: string[];
  }) => {
    setSaving(true);
    try {
      if (selectedTemplate?.id) {
        await promptTemplatesApi.update(selectedTemplate.id, data);
      } else {
        const created = await promptTemplatesApi.create(data);
        setSelectedId(created.id);
        setSelectedTemplate(created);
        setIsCreating(false);
      }
      fetchTemplates();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to save template');
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string) => {
    try {
      await promptTemplatesApi.delete(id);
      if (selectedId === id) {
        setSelectedId(null);
        setSelectedTemplate(null);
      }
      fetchTemplates();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to delete template');
    }
  };

  const handlePublish = async (id: string) => {
    try {
      const updated = await promptTemplatesApi.publish(id);
      if (selectedId === id) setSelectedTemplate(updated);
      fetchTemplates();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to publish template');
    }
  };

  const handleDuplicate = async (tmpl: PromptTemplateSummary) => {
    try {
      const full = await promptTemplatesApi.get(tmpl.id);
      const created = await promptTemplatesApi.create({
        name: `${full.name} (copy)`,
        template: full.template,
        description: full.description,
        mode: full.mode,
        tags: full.tags,
      });
      setSelectedId(created.id);
      setSelectedTemplate(created);
      setIsCreating(false);
      fetchTemplates();
    } catch (e) {
      setError(e instanceof Error ? e.message : 'Failed to duplicate template');
    }
  };

  const totalPages = Math.ceil(total / perPage);

  return (
    <div className="flex h-[calc(100vh-4rem)]">
      {/* Left panel: template list */}
      <div className="w-80 border-r border-slate-200 dark:border-slate-700 flex flex-col bg-white dark:bg-slate-900">
        {/* Header */}
        <div className="px-4 py-4 border-b border-slate-200 dark:border-slate-700">
          <div className="flex items-center justify-between mb-3">
            <h2 className="text-lg font-semibold text-slate-900 dark:text-slate-100 flex items-center gap-2">
              <FileCode className="w-5 h-5 text-indigo-500" />
              {t('prompts.title', 'Prompt Templates')}
            </h2>
            <button
              onClick={handleCreate}
              className="p-1.5 bg-indigo-600 text-white rounded-lg hover:bg-indigo-700"
              title={t('prompts.create', 'New template')}
            >
              <Plus className="w-4 h-4" />
            </button>
          </div>

          {/* Search */}
          <div className="relative mb-2">
            <Search className="absolute left-2.5 top-2 w-4 h-4 text-slate-400" />
            <input
              type="text"
              value={search}
              onChange={(e) => { setSearch(e.target.value); setPage(1); }}
              placeholder={t('common.search')}
              className="w-full pl-8 pr-3 py-1.5 border border-slate-300 dark:border-slate-600 rounded-lg bg-white dark:bg-slate-800 text-sm"
            />
          </div>

          {/* Tag filter */}
          {availableTags.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {availableTags.map((tag) => (
                <button
                  key={tag}
                  onClick={() => { setSelectedTag(selectedTag === tag ? null : tag); setPage(1); }}
                  className={`inline-flex items-center gap-1 px-2 py-0.5 text-xs rounded-full transition-colors ${
                    selectedTag === tag
                      ? 'bg-indigo-100 dark:bg-indigo-900/40 text-indigo-700 dark:text-indigo-300'
                      : 'bg-slate-100 dark:bg-slate-700 text-slate-600 dark:text-slate-400 hover:bg-slate-200 dark:hover:bg-slate-600'
                  }`}
                >
                  <Tag className="w-2.5 h-2.5" />
                  {tag}
                </button>
              ))}
            </div>
          )}
        </div>

        {/* Template list */}
        <div className="flex-1 overflow-y-auto">
          {loading ? (
            <div className="flex items-center justify-center py-12">
              <div className="h-6 w-6 animate-spin rounded-full border-2 border-indigo-200 border-t-indigo-600" />
            </div>
          ) : error ? (
            <div className="p-4 text-center text-sm text-red-600 dark:text-red-400">{error}</div>
          ) : templates.length === 0 ? (
            <div className="p-4 text-center text-sm text-slate-500 dark:text-slate-400">
              {t('prompts.empty', 'No templates yet. Create one to get started.')}
            </div>
          ) : (
            <div className="divide-y divide-slate-100 dark:divide-slate-800">
              {templates.map((tmpl) => (
                <div
                  key={tmpl.id}
                  onClick={() => handleSelect(tmpl.id)}
                  className={`px-4 py-3 cursor-pointer hover:bg-slate-50 dark:hover:bg-slate-800 transition-colors group ${
                    selectedId === tmpl.id ? 'bg-indigo-50 dark:bg-indigo-900/20 border-r-2 border-indigo-500' : ''
                  }`}
                >
                  <div className="flex items-start justify-between">
                    <div className="flex-1 min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span className="text-sm font-medium text-slate-900 dark:text-slate-100 truncate">
                          {tmpl.name}
                        </span>
                        {tmpl.is_published && (
                          <CheckCircle className="w-3.5 h-3.5 text-emerald-500 flex-shrink-0" />
                        )}
                      </div>
                      {tmpl.description && (
                        <p className="text-xs text-slate-500 dark:text-slate-400 truncate mt-0.5">
                          {tmpl.description}
                        </p>
                      )}
                      <div className="flex items-center gap-2 mt-1">
                        <span className="text-xs px-1.5 py-0.5 bg-slate-100 dark:bg-slate-700 text-slate-600 dark:text-slate-400 rounded">
                          {tmpl.mode}
                        </span>
                        <span className="text-xs text-slate-400">v{tmpl.version}</span>
                      </div>
                    </div>
                    <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                      <button
                        onClick={(e) => { e.stopPropagation(); handleDuplicate(tmpl); }}
                        className="p-1 text-slate-400 hover:text-slate-600 dark:hover:text-slate-300"
                        title={t('common.copy')}
                      >
                        <Copy className="w-3.5 h-3.5" />
                      </button>
                      <button
                        onClick={(e) => { e.stopPropagation(); handlePublish(tmpl.id); }}
                        className="p-1 text-slate-400 hover:text-emerald-600"
                        title={t('prompts.publish', 'Publish')}
                      >
                        <CheckCircle className="w-3.5 h-3.5" />
                      </button>
                      <button
                        onClick={(e) => { e.stopPropagation(); handleDelete(tmpl.id); }}
                        className="p-1 text-slate-400 hover:text-red-500"
                        title={t('common.delete')}
                      >
                        <Trash2 className="w-3.5 h-3.5" />
                      </button>
                    </div>
                  </div>
                  {tmpl.tags.length > 0 && (
                    <div className="flex flex-wrap gap-1 mt-1.5">
                      {tmpl.tags.map((tag) => (
                        <span key={tag} className="text-[10px] px-1.5 py-0.5 bg-slate-50 dark:bg-slate-800 text-slate-500 dark:text-slate-400 rounded">
                          {tag}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>
          )}
        </div>

        {/* Pagination */}
        {totalPages > 1 && (
          <div className="px-4 py-2 border-t border-slate-200 dark:border-slate-700 flex items-center justify-between text-xs text-slate-500">
            <span>{total} {t('prompts.templates', 'templates')}</span>
            <div className="flex items-center gap-1">
              <button
                onClick={() => setPage(Math.max(1, page - 1))}
                disabled={page <= 1}
                className="px-2 py-1 rounded hover:bg-slate-100 dark:hover:bg-slate-700 disabled:opacity-50"
              >
                &lt;
              </button>
              <span>{page}/{totalPages}</span>
              <button
                onClick={() => setPage(Math.min(totalPages, page + 1))}
                disabled={page >= totalPages}
                className="px-2 py-1 rounded hover:bg-slate-100 dark:hover:bg-slate-700 disabled:opacity-50"
              >
                &gt;
              </button>
            </div>
          </div>
        )}
      </div>

      {/* Right panel: editor or empty state */}
      <div className="flex-1 bg-slate-50 dark:bg-slate-900">
        {isCreating || selectedTemplate ? (
          <TemplateEditor
            template={selectedTemplate}
            onSave={handleSave}
            onCancel={() => { setIsCreating(false); setSelectedId(null); setSelectedTemplate(null); }}
            saving={saving}
          />
        ) : (
          <div className="flex flex-col items-center justify-center h-full text-slate-400 dark:text-slate-500">
            <FileCode className="w-12 h-12 mb-3 opacity-50" />
            <p className="text-sm">{t('prompts.selectOrCreate', 'Select a template or create a new one')}</p>
            <button
              onClick={handleCreate}
              className="mt-4 inline-flex items-center gap-1.5 px-4 py-2 text-sm bg-indigo-600 text-white rounded-lg hover:bg-indigo-700"
            >
              <Plus className="w-4 h-4" />
              {t('prompts.newTemplate', 'New Template')}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
