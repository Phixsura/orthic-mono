import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';
import { useAuthStore } from '@/stores/auth';
import { X, Loader2, Users, FolderKanban } from 'lucide-react';

interface CreateWorkspaceDialogProps {
  open: boolean;
  onClose: () => void;
  onSuccess?: () => void;
}

export function CreateWorkspaceDialog({ open, onClose, onSuccess }: CreateWorkspaceDialogProps) {
  const { t } = useTranslation();
  const { createWorkspace, switchWorkspace } = useAuthStore();
  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [workspaceType, setWorkspaceType] = useState<'team' | 'project'>('team');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const generateSlug = (name: string) => {
    return name
      .toLowerCase()
      .replace(/[^a-z0-9\s-]/g, '')
      .replace(/\s+/g, '-')
      .replace(/-+/g, '-')
      .substring(0, 50);
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      setError(t('workspace.nameRequired'));
      return;
    }

    setLoading(true);
    setError(null);

    const workspace = await createWorkspace({
      name: name.trim(),
      slug: generateSlug(name),
      description: description.trim() || undefined,
      workspace_type: workspaceType,
    });

    if (workspace) {
      // Switch to the new workspace
      await switchWorkspace(workspace.id);
      setName('');
      setDescription('');
      setWorkspaceType('team');
      onSuccess?.();
      onClose();
    } else {
      setError(t('workspace.createFailed'));
    }

    setLoading(false);
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      {/* Backdrop */}
      <div className="absolute inset-0 bg-black/50 backdrop-blur-sm" onClick={onClose} />

      {/* Dialog */}
      <div className="relative z-10 w-full max-w-md rounded-xl border border-slate-200 bg-white p-6 shadow-xl">
        {/* Header */}
        <div className="flex items-center justify-between mb-6">
          <h2 className="text-lg font-semibold text-slate-900">{t('workspace.create')}</h2>
          <button
            onClick={onClose}
            className="p-1.5 rounded-lg transition-colors text-slate-400 hover:text-slate-600 hover:bg-slate-100"
            title={t('common.close')}
          >
            <X className="h-5 w-5" />
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="space-y-5">
          {/* Workspace Type */}
          <div>
            <label className="block text-sm font-medium mb-2 text-slate-700">{t('workspace.type')}</label>
            <div className="flex gap-3">
              <button
                type="button"
                onClick={() => setWorkspaceType('team')}
                className={cn(
                  'flex-1 flex items-center justify-center gap-2 px-4 py-3 rounded-xl border-2 transition-all',
                  workspaceType === 'team'
                    ? 'border-indigo-500 bg-indigo-50 text-indigo-600'
                    : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50 hover:border-slate-300'
                )}
              >
                <Users className="h-5 w-5" />
                <span className="font-medium">{t('workspace.team')}</span>
              </button>
              <button
                type="button"
                onClick={() => setWorkspaceType('project')}
                className={cn(
                  'flex-1 flex items-center justify-center gap-2 px-4 py-3 rounded-xl border-2 transition-all',
                  workspaceType === 'project'
                    ? 'border-indigo-500 bg-indigo-50 text-indigo-600'
                    : 'border-slate-200 bg-white text-slate-600 hover:bg-slate-50 hover:border-slate-300'
                )}
              >
                <FolderKanban className="h-5 w-5" />
                <span className="font-medium">{t('workspace.project')}</span>
              </button>
            </div>
          </div>

          {/* Name */}
          <div>
            <label className="block text-sm font-medium mb-2 text-slate-700">{t('workspace.name')}</label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder={t('workspace.namePlaceholder')}
              className="w-full px-4 py-2.5 rounded-lg border border-slate-200 bg-white text-slate-900 placeholder-slate-400 transition-all focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              autoFocus
            />
          </div>

          {/* Description */}
          <div>
            <label className="block text-sm font-medium mb-2 text-slate-700">
              {t('workspace.description')}
              <span className="font-normal ml-1 text-slate-400">({t('common.optional')})</span>
            </label>
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder={t('workspace.descriptionPlaceholder')}
              rows={3}
              className="w-full px-4 py-2.5 rounded-lg border border-slate-200 bg-white text-slate-900 placeholder-slate-400 transition-all resize-none focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>

          {/* Error */}
          {error && <p className="text-sm text-rose-600">{error}</p>}

          {/* Actions */}
          <div className="flex gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              disabled={loading}
              className={cn(
                'flex-1 px-4 py-2.5 rounded-lg font-medium transition-all',
                'border border-slate-200 bg-white text-slate-700 hover:bg-slate-50',
                loading && 'opacity-50 cursor-not-allowed'
              )}
            >
              {t('common.cancel')}
            </button>
            <button
              type="submit"
              disabled={loading || !name.trim()}
              className={cn(
                'flex-1 px-4 py-2.5 rounded-lg font-medium transition-all',
                'bg-indigo-600 text-white shadow-sm',
                'hover:bg-indigo-700',
                (loading || !name.trim()) && 'opacity-50 cursor-not-allowed'
              )}
            >
              {loading ? (
                <span className="flex items-center justify-center gap-2">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  {t('workspace.creating')}
                </span>
              ) : (
                t('workspace.create')
              )}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
