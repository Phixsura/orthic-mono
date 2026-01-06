import { useState } from 'react';
import { cn } from '@/lib/utils';
import { useTheme } from '@/contexts/ThemeContext';
import { useAuthStore } from '@/stores/auth';
import { X, Loader2, Users, FolderKanban } from 'lucide-react';

interface CreateWorkspaceDialogProps {
  open: boolean;
  onClose: () => void;
  onSuccess?: () => void;
}

export function CreateWorkspaceDialog({ open, onClose, onSuccess }: CreateWorkspaceDialogProps) {
  const { theme } = useTheme();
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
      setError('Workspace name is required');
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
      setError('Failed to create workspace. Please try again.');
    }

    setLoading(false);
  };

  if (!open) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center">
      {/* Backdrop */}
      <div
        className="absolute inset-0 bg-black/50"
        onClick={onClose}
      />

      {/* Dialog */}
      <div
        className={cn(
          'relative z-10 w-full max-w-md rounded-2xl p-6 shadow-xl',
          theme.card_bg
        )}
      >
        {/* Header */}
        <div className="flex items-center justify-between mb-6">
          <h2 className={cn('text-lg font-semibold', theme.text_primary)}>
            Create Workspace
          </h2>
          <button
            onClick={onClose}
            className={cn(
              'p-1 rounded-lg transition-colors',
              theme.sidebar_item_hover
            )}
          >
            <X className={cn('h-5 w-5', theme.text_tertiary)} />
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="space-y-4">
          {/* Workspace Type */}
          <div>
            <label className={cn('block text-sm font-medium mb-2', theme.text_secondary)}>
              Type
            </label>
            <div className="flex gap-3">
              <button
                type="button"
                onClick={() => setWorkspaceType('team')}
                className={cn(
                  'flex-1 flex items-center justify-center gap-2 px-4 py-3 rounded-xl border transition-all',
                  workspaceType === 'team'
                    ? cn(theme.accent_bg, 'border-transparent')
                    : cn(theme.border_base, theme.sidebar_item_hover)
                )}
              >
                <Users className={cn(
                  'h-5 w-5',
                  workspaceType === 'team' ? theme.accent_color : theme.text_tertiary
                )} />
                <span className={cn(
                  'font-medium',
                  workspaceType === 'team' ? theme.accent_color : theme.text_secondary
                )}>
                  Team
                </span>
              </button>
              <button
                type="button"
                onClick={() => setWorkspaceType('project')}
                className={cn(
                  'flex-1 flex items-center justify-center gap-2 px-4 py-3 rounded-xl border transition-all',
                  workspaceType === 'project'
                    ? cn(theme.accent_bg, 'border-transparent')
                    : cn(theme.border_base, theme.sidebar_item_hover)
                )}
              >
                <FolderKanban className={cn(
                  'h-5 w-5',
                  workspaceType === 'project' ? theme.accent_color : theme.text_tertiary
                )} />
                <span className={cn(
                  'font-medium',
                  workspaceType === 'project' ? theme.accent_color : theme.text_secondary
                )}>
                  Project
                </span>
              </button>
            </div>
          </div>

          {/* Name */}
          <div>
            <label className={cn('block text-sm font-medium mb-2', theme.text_secondary)}>
              Name
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="e.g., Marketing Team"
              className={cn(
                'w-full px-4 py-2.5 rounded-xl border transition-colors',
                'focus:outline-none focus:ring-2',
                theme.border_base,
                theme.mode === 'dark' ? 'bg-zinc-800' : 'bg-white',
                theme.text_primary,
                'placeholder:' + theme.text_tertiary,
                'focus:ring-blue-500/20 focus:border-blue-500'
              )}
              autoFocus
            />
          </div>

          {/* Description */}
          <div>
            <label className={cn('block text-sm font-medium mb-2', theme.text_secondary)}>
              Description
              <span className={cn('font-normal ml-1', theme.text_tertiary)}>(optional)</span>
            </label>
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="What is this workspace for?"
              rows={3}
              className={cn(
                'w-full px-4 py-2.5 rounded-xl border transition-colors resize-none',
                'focus:outline-none focus:ring-2',
                theme.border_base,
                theme.mode === 'dark' ? 'bg-zinc-800' : 'bg-white',
                theme.text_primary,
                'placeholder:' + theme.text_tertiary,
                'focus:ring-blue-500/20 focus:border-blue-500'
              )}
            />
          </div>

          {/* Error */}
          {error && (
            <p className="text-sm text-red-500">{error}</p>
          )}

          {/* Actions */}
          <div className="flex gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              disabled={loading}
              className={cn(
                'flex-1 px-4 py-2.5 rounded-xl font-medium transition-colors',
                theme.border_base,
                'border',
                theme.text_secondary,
                theme.sidebar_item_hover,
                loading && 'opacity-50 cursor-not-allowed'
              )}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={loading || !name.trim()}
              className={cn(
                'flex-1 px-4 py-2.5 rounded-xl font-medium transition-colors',
                'bg-blue-600 text-white hover:bg-blue-700',
                (loading || !name.trim()) && 'opacity-50 cursor-not-allowed'
              )}
            >
              {loading ? (
                <span className="flex items-center justify-center gap-2">
                  <Loader2 className="h-4 w-4 animate-spin" />
                  Creating...
                </span>
              ) : (
                'Create Workspace'
              )}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
