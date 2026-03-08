/**
 * CloneBuiltInDialog - Dialog for cloning built-in dashboards to custom projects
 */

import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { X, Copy, Folder, Plus } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDashboardStore, selectProjects } from '@/stores/dashboard';
import type { BuiltInDashboardType } from '@/types/dashboard';
import { BUILT_IN_DASHBOARDS } from '@/types/dashboard';

interface CloneBuiltInDialogProps {
  isOpen: boolean;
  onClose: () => void;
  builtInType: BuiltInDashboardType;
}

export function CloneBuiltInDialog({ isOpen, onClose, builtInType }: CloneBuiltInDialogProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const projects = useDashboardStore(selectProjects);
  const { createProject, cloneBuiltInDashboard } = useDashboardStore();

  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [newProjectName, setNewProjectName] = useState('');
  const [showNewProject, setShowNewProject] = useState(false);
  const [error, setError] = useState('');

  const builtInMeta = BUILT_IN_DASHBOARDS.find((d) => d.type === builtInType);

  // Reset form when dialog opens
  useEffect(() => {
    if (isOpen) {
      setSelectedProjectId(projects.length > 0 ? projects[0].id : null);
      setNewProjectName('');
      setShowNewProject(projects.length === 0);
      setError('');
    }
  }, [isOpen, projects]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();

    let targetProjectId = selectedProjectId;

    // Create new project if needed
    if (showNewProject) {
      if (!newProjectName.trim()) {
        setError(t('metrics.projectNameRequired', 'Project name is required'));
        return;
      }
      const newProject = await createProject(newProjectName.trim());
      targetProjectId = newProject.id;
    }

    if (!targetProjectId) {
      setError(t('metrics.selectProject', 'Please select a project'));
      return;
    }

    // Clone the dashboard (now async)
    const clonedDashboard = await cloneBuiltInDashboard(builtInType, targetProjectId);

    if (clonedDashboard) {
      onClose();
      // Navigate to the cloned dashboard with the correct backend ID
      navigate(`/metrics/custom/${targetProjectId}/${clonedDashboard.id}`);
    } else {
      setError(t('metrics.cloneFailed', 'Failed to clone dashboard'));
    }
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
      <div className="bg-white dark:bg-gray-800 rounded-xl shadow-2xl w-full max-w-md animate-in fade-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
          <div className="flex items-center gap-3">
            <div className="p-2 bg-primary-50 dark:bg-primary-900/30 rounded-lg">
              <Copy className="w-5 h-5 text-primary-600 dark:text-primary-400" />
            </div>
            <div>
              <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
                {t('metrics.cloneDashboard', 'Clone Dashboard')}
              </h3>
              <p className="text-sm text-gray-500 dark:text-gray-400">
                {builtInMeta?.title ?? builtInType}
              </p>
            </div>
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
          <p className="text-sm text-gray-600 dark:text-gray-400">
            {t(
              'metrics.cloneDescription',
              'Clone this built-in dashboard to a custom project where you can edit and customize it.'
            )}
          </p>

          {/* Project selection */}
          {!showNewProject && projects.length > 0 ? (
            <div>
              <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-2">
                {t('metrics.selectTargetProject', 'Select Target Project')}
              </label>
              <div className="space-y-2">
                {projects.map((project) => (
                  <label
                    key={project.id}
                    className={cn(
                      'flex items-center gap-3 p-3 border rounded-lg cursor-pointer transition-colors',
                      selectedProjectId === project.id
                        ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20'
                        : 'border-gray-200 dark:border-gray-700 hover:border-gray-300 dark:hover:border-gray-600'
                    )}
                  >
                    <input
                      type="radio"
                      name="project"
                      value={project.id}
                      checked={selectedProjectId === project.id}
                      onChange={() => setSelectedProjectId(project.id)}
                      className="text-primary-600 focus:ring-primary-500"
                    />
                    <Folder className="w-5 h-5 text-gray-400" />
                    <div className="flex-1">
                      <p className="text-sm font-medium text-gray-900 dark:text-gray-100">
                        {project.name}
                      </p>
                      {project.description && (
                        <p className="text-xs text-gray-500 dark:text-gray-400 truncate">
                          {project.description}
                        </p>
                      )}
                    </div>
                  </label>
                ))}
              </div>
              <button
                type="button"
                onClick={() => setShowNewProject(true)}
                className="mt-3 flex items-center gap-2 text-sm text-primary-600 dark:text-primary-400 hover:underline"
              >
                <Plus className="w-4 h-4" />
                {t('metrics.createNewProject', 'Create new project')}
              </button>
            </div>
          ) : (
            <div>
              <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                {t('metrics.newProjectName', 'New Project Name')} *
              </label>
              <input
                type="text"
                value={newProjectName}
                onChange={(e) => {
                  setNewProjectName(e.target.value);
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
              {projects.length > 0 && (
                <button
                  type="button"
                  onClick={() => {
                    setShowNewProject(false);
                    setNewProjectName('');
                    setError('');
                  }}
                  className="mt-2 text-sm text-gray-500 dark:text-gray-400 hover:underline"
                >
                  {t('metrics.selectExistingProject', 'Select existing project instead')}
                </button>
              )}
            </div>
          )}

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
              className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
            >
              <Copy className="w-4 h-4" />
              {t('metrics.clone', 'Clone')}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
