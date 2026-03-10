/**
 * CreateProjectDialog - Dialog for creating/editing projects
 */

import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { X, Folder } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDashboardStore, selectProjectById } from '@/stores/dashboard';

interface CreateProjectDialogProps {
  isOpen: boolean;
  onClose: () => void;
  editingProjectId?: string | null;
}

export function CreateProjectDialog({ isOpen, onClose, editingProjectId }: CreateProjectDialogProps) {
  const { t } = useTranslation();
  const { createProject, updateProject } = useDashboardStore();
  const existingProject = useDashboardStore(selectProjectById(editingProjectId ?? ''));

  const [name, setName] = useState('');
  const [description, setDescription] = useState('');
  const [error, setError] = useState('');

  // Reset form when dialog opens
  useEffect(() => {
    if (isOpen) {
      if (existingProject) {
        setName(existingProject.name);
        setDescription(existingProject.description ?? '');
      } else {
        setName('');
        setDescription('');
      }
      setError('');
    }
  }, [isOpen, existingProject]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    if (!name.trim()) {
      setError(t('metrics.projectNameRequired', 'Project name is required'));
      return;
    }

    if (editingProjectId && existingProject) {
      await updateProject(editingProjectId, {
        name: name.trim(),
        description: description.trim() || undefined,
      });
    } else {
      await createProject(name.trim(), description.trim() || undefined);
    }

    onClose();
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
      <div className="bg-white dark:bg-gray-800 rounded-xl shadow-2xl w-full max-w-md animate-in fade-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
          <div className="flex items-center gap-3">
            <div className="p-2 bg-primary-50 dark:bg-primary-900/30 rounded-lg">
              <Folder className="w-5 h-5 text-primary-600 dark:text-primary-400" />
            </div>
            <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
              {editingProjectId
                ? t('metrics.editProject', 'Edit Project')
                : t('metrics.createProject', 'Create Project')}
            </h3>
          </div>
          <button
            onClick={onClose}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded-md hover:bg-gray-100 dark:hover:bg-gray-700"
            title={t('common.close')}
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="p-4 space-y-4">
          <div>
            <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
              {t('metrics.projectName', 'Project Name')} *
            </label>
            <input
              type="text"
              value={name}
              onChange={(e) => {
                setName(e.target.value);
                setError('');
              }}
              placeholder={t('metrics.projectNamePlaceholder', 'e.g., Production Monitoring')}
              className={cn(
                'w-full px-3 py-2 text-sm border rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100',
                'focus:outline-none focus:ring-2 focus:ring-primary-500 focus:border-transparent',
                error
                  ? 'border-red-500 dark:border-red-400'
                  : 'border-gray-300 dark:border-gray-600'
              )}
              autoFocus
            />
            {error && (
              <p className="mt-1 text-sm text-red-600 dark:text-red-400">{error}</p>
            )}
          </div>

          <div>
            <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
              {t('metrics.projectDescription', 'Description')}
            </label>
            <textarea
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder={t('metrics.projectDescriptionPlaceholder', 'Optional description for this project')}
              rows={3}
              className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500 focus:border-transparent resize-none"
            />
          </div>

          {/* Actions */}
          <div className="flex justify-end gap-3 pt-2">
            <button
              type="button"
              onClick={onClose}
              className="px-4 py-2 text-sm font-medium text-gray-700 dark:text-gray-300 bg-white dark:bg-gray-700 border border-gray-300 dark:border-gray-600 rounded-lg hover:bg-gray-50 dark:hover:bg-gray-600 transition-colors"
            >
              {t('common.cancel', 'Cancel')}
            </button>
            <button
              type="submit"
              className="px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
            >
              {editingProjectId
                ? t('common.save', 'Save')
                : t('common.create', 'Create')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
