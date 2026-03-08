/**
 * CreateDashboardDialog - Dialog for creating/editing dashboards
 */

import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { X, LayoutDashboard } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDashboardStore, selectDashboardById } from '@/stores/dashboard';

interface CreateDashboardDialogProps {
  isOpen: boolean;
  onClose: () => void;
  projectId: string;
  editingDashboardId?: string | null;
}

export function CreateDashboardDialog({
  isOpen,
  onClose,
  projectId,
  editingDashboardId,
}: CreateDashboardDialogProps) {
  const { t } = useTranslation();
  const { createDashboardInProject, updateDashboard } = useDashboardStore();
  const existingDashboard = useDashboardStore(selectDashboardById(editingDashboardId ?? ''));

  const [title, setTitle] = useState('');
  const [description, setDescription] = useState('');
  const [tags, setTags] = useState('');
  const [error, setError] = useState('');

  // Reset form when dialog opens
  useEffect(() => {
    if (isOpen) {
      if (existingDashboard) {
        setTitle(existingDashboard.title);
        setDescription(existingDashboard.description ?? '');
        setTags(existingDashboard.tags?.join(', ') ?? '');
      } else {
        setTitle('');
        setDescription('');
        setTags('');
      }
      setError('');
    }
  }, [isOpen, existingDashboard]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    if (!title.trim()) {
      setError(t('metrics.dashboardTitleRequired', 'Dashboard title is required'));
      return;
    }

    const tagsArray = tags
      .split(',')
      .map((t) => t.trim())
      .filter((t) => t.length > 0);

    if (editingDashboardId && existingDashboard) {
      updateDashboard(editingDashboardId, {
        title: title.trim(),
        description: description.trim() || undefined,
        tags: tagsArray.length > 0 ? tagsArray : undefined,
      });
    } else {
      const dashboard = await createDashboardInProject(projectId, title.trim());
      if (description.trim() || tagsArray.length > 0) {
        updateDashboard(dashboard.id, {
          description: description.trim() || undefined,
          tags: tagsArray.length > 0 ? tagsArray : undefined,
        });
      }
    }

    onClose();
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 backdrop-blur-sm animate-in fade-in duration-200">
      <div className="bg-white rounded-2xl shadow-2xl w-full max-w-md mx-4 animate-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-5 border-b border-slate-100">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 flex items-center justify-center bg-indigo-50 rounded-xl">
              <LayoutDashboard className="w-5 h-5 text-indigo-600" />
            </div>
            <div>
              <h3 className="text-lg font-semibold text-slate-900">
                {editingDashboardId
                  ? t('metrics.editDashboard', 'Edit Dashboard')
                  : t('metrics.createDashboard', 'Create Dashboard')}
              </h3>
              <p className="text-xs text-slate-500">
                {editingDashboardId ? 'Update dashboard details' : 'Add a new dashboard to your project'}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-2 text-slate-400 hover:text-slate-600 hover:bg-slate-100 rounded-lg transition-colors"
            title={t('common.close')}
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="p-6 space-y-5">
          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">
              {t('metrics.dashboardTitle', 'Title')} <span className="text-rose-500">*</span>
            </label>
            <input
              type="text"
              value={title}
              onChange={(e) => {
                setTitle(e.target.value);
                setError('');
              }}
              placeholder={t('metrics.dashboardTitlePlaceholder', 'e.g., API Gateway Overview')}
              className={cn(
                'w-full px-4 py-3 text-sm border rounded-xl bg-white text-slate-900 placeholder-slate-400',
                'focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500 transition-all',
                error
                  ? 'border-rose-400 focus:ring-rose-500/20 focus:border-rose-500'
                  : 'border-slate-200'
              )}
              autoFocus
            />
            {error && (
              <p className="mt-2 text-sm text-rose-600 flex items-center gap-1">
                <span className="w-1 h-1 bg-rose-500 rounded-full" />
                {error}
              </p>
            )}
          </div>

          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">
              {t('metrics.dashboardDescription', 'Description')}
            </label>
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder={t('metrics.dashboardDescriptionPlaceholder', 'Optional description')}
              rows={2}
              className="w-full px-4 py-3 text-sm border border-slate-200 rounded-xl bg-white text-slate-900 placeholder-slate-400 focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500 transition-all resize-none"
            />
          </div>

          <div>
            <label className="block text-sm font-medium text-slate-700 mb-2">
              {t('metrics.dashboardTags', 'Tags')}
            </label>
            <input
              type="text"
              value={tags}
              onChange={(e) => setTags(e.target.value)}
              placeholder={t('metrics.dashboardTagsPlaceholder', 'e.g., production, gateway')}
              className="w-full px-4 py-3 text-sm border border-slate-200 rounded-xl bg-white text-slate-900 placeholder-slate-400 focus:outline-none focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500 transition-all"
            />
            <p className="mt-2 text-xs text-slate-500">
              {t('metrics.dashboardTagsHint', 'Separate multiple tags with commas')}
            </p>
          </div>

          {/* Actions */}
          <div className="flex justify-end gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2.5 text-sm font-medium text-slate-700 bg-white border border-slate-200 rounded-xl hover:bg-slate-50 hover:border-slate-300 transition-all"
            >
              {t('common.cancel', 'Cancel')}
            </button>
            <button
              type="submit"
              className="px-5 py-2.5 text-sm font-medium text-white bg-indigo-600 rounded-xl hover:bg-indigo-700 shadow-sm hover:shadow transition-all"
            >
              {editingDashboardId
                ? t('common.save', 'Save Changes')
                : t('common.create', 'Create Dashboard')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
