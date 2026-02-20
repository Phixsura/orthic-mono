/**
 * ClonePanelDialog - Dialog for cloning individual panels to custom dashboards
 *
 * Allows users to clone a single panel from built-in dashboards to any existing
 * custom dashboard or to create a new dashboard for the panel.
 */

import { useState, useEffect, useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import { X, Copy, Folder, LayoutDashboard, Plus, ChevronRight } from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDashboardStore, selectProjects } from '@/stores/dashboard';
import type { Panel, ProjectDashboard } from '@/types/dashboard';
import { clonePanel } from '@/types/dashboard';

interface ClonePanelDialogProps {
  isOpen: boolean;
  onClose: () => void;
  panel: Panel;
}

export function ClonePanelDialog({ isOpen, onClose, panel }: ClonePanelDialogProps) {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const projects = useDashboardStore(selectProjects);
  const getDashboardsByProject = useDashboardStore((state) => state.getDashboardsByProject);
  const { createProject, createDashboardInProject, addPanelElement } = useDashboardStore();

  // Form state
  const [selectedProjectId, setSelectedProjectId] = useState<string | null>(null);
  const [selectedDashboardId, setSelectedDashboardId] = useState<string | null>(null);
  const [mode, setMode] = useState<'existing' | 'new-dashboard' | 'new-project'>('existing');
  const [newDashboardName, setNewDashboardName] = useState('');
  const [newProjectName, setNewProjectName] = useState('');
  const [error, setError] = useState('');

  // Get dashboards for selected project
  const dashboards: ProjectDashboard[] = useMemo(
    () => (selectedProjectId ? getDashboardsByProject(selectedProjectId) : []),
    [selectedProjectId, getDashboardsByProject]
  );

  // Reset form when dialog opens
  useEffect(() => {
    if (isOpen) {
      if (projects.length > 0) {
        const firstProjectId = projects[0].id;
        setSelectedProjectId(firstProjectId);
        const firstProjectDashboards = getDashboardsByProject(firstProjectId);
        if (firstProjectDashboards.length > 0) {
          setSelectedDashboardId(firstProjectDashboards[0].id);
          setMode('existing');
        } else {
          setSelectedDashboardId(null);
          setMode('new-dashboard');
        }
      } else {
        setSelectedProjectId(null);
        setSelectedDashboardId(null);
        setMode('new-project');
      }
      setNewDashboardName(`${panel.title} Dashboard`);
      setNewProjectName('My Project');
      setError('');
    }
  }, [isOpen, projects, panel.title, getDashboardsByProject]);

  // Update dashboard selection when project changes
  useEffect(() => {
    if (selectedProjectId) {
      const projectDashboards = getDashboardsByProject(selectedProjectId);
      if (projectDashboards.length > 0) {
        setSelectedDashboardId(projectDashboards[0].id);
        if (mode === 'new-project') setMode('existing');
      } else {
        setSelectedDashboardId(null);
        if (mode === 'existing') setMode('new-dashboard');
      }
    }
  }, [selectedProjectId, getDashboardsByProject, mode]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');

    let targetProjectId = selectedProjectId;
    let targetDashboardId = selectedDashboardId;

    try {
      // Create new project if needed
      if (mode === 'new-project') {
        if (!newProjectName.trim()) {
          setError(t('metrics.projectNameRequired', 'Project name is required'));
          return;
        }
        const newProject = await createProject(newProjectName.trim());
        targetProjectId = newProject.id;

        // Also create a new dashboard in the new project
        if (!newDashboardName.trim()) {
          setError(t('metrics.dashboardNameRequired', 'Dashboard name is required'));
          return;
        }
        const newDashboard = await createDashboardInProject(targetProjectId, newDashboardName.trim());
        targetDashboardId = newDashboard.id;
      }
      // Create new dashboard in existing project
      else if (mode === 'new-dashboard') {
        if (!targetProjectId) {
          setError(t('metrics.selectProject', 'Please select a project'));
          return;
        }
        if (!newDashboardName.trim()) {
          setError(t('metrics.dashboardNameRequired', 'Dashboard name is required'));
          return;
        }
        const newDashboard = await createDashboardInProject(targetProjectId, newDashboardName.trim());
        targetDashboardId = newDashboard.id;
      }
      // Add to existing dashboard
      else {
        if (!targetProjectId) {
          setError(t('metrics.selectProject', 'Please select a project'));
          return;
        }
        if (!targetDashboardId) {
          setError(t('metrics.selectDashboard', 'Please select a dashboard'));
          return;
        }
      }

      // Clone the panel with new ID
      const clonedPanel = clonePanel(panel);

      // Add cloned panel to target dashboard
      addPanelElement(targetDashboardId!, clonedPanel);

      // Navigate to the dashboard
      navigate(`/metrics/custom/${targetProjectId}/${targetDashboardId}`);
      onClose();
    } catch (err) {
      console.error('Failed to clone panel:', err);
      setError(t('metrics.cloneFailed', 'Failed to clone panel'));
    }
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
      <div className="bg-white dark:bg-gray-800 rounded-xl shadow-2xl w-full max-w-lg animate-in fade-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
          <div className="flex items-center gap-3">
            <div className="p-2 bg-primary-50 dark:bg-primary-900/30 rounded-lg">
              <Copy className="w-5 h-5 text-primary-600 dark:text-primary-400" />
            </div>
            <div>
              <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
                {t('metrics.clonePanel', 'Clone Panel')}
              </h3>
              <p className="text-sm text-gray-500 dark:text-gray-400 truncate max-w-[280px]">
                {panel.title}
              </p>
            </div>
          </div>
          <button
            onClick={onClose}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded-md hover:bg-gray-100 dark:hover:bg-gray-700"
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Form */}
        <form onSubmit={handleSubmit} className="p-4 space-y-4">
          <p className="text-sm text-gray-600 dark:text-gray-400">
            {t(
              'metrics.clonePanelDescription',
              'Clone this panel to a custom dashboard where you can edit and customize it.'
            )}
          </p>

          {/* Mode selection */}
          <div className="space-y-2">
            {/* Existing dashboard option */}
            {projects.length > 0 && dashboards.length > 0 && (
              <label
                className={cn(
                  'flex items-center gap-3 p-3 border rounded-lg cursor-pointer transition-colors',
                  mode === 'existing'
                    ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20'
                    : 'border-gray-200 dark:border-gray-700 hover:border-gray-300'
                )}
              >
                <input
                  type="radio"
                  name="mode"
                  checked={mode === 'existing'}
                  onChange={() => setMode('existing')}
                  className="text-primary-600 focus:ring-primary-500"
                />
                <LayoutDashboard className="w-5 h-5 text-gray-400" />
                <span className="text-sm text-gray-900 dark:text-gray-100">
                  {t('metrics.addToExisting', 'Add to existing dashboard')}
                </span>
              </label>
            )}

            {/* New dashboard option */}
            {projects.length > 0 && (
              <label
                className={cn(
                  'flex items-center gap-3 p-3 border rounded-lg cursor-pointer transition-colors',
                  mode === 'new-dashboard'
                    ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20'
                    : 'border-gray-200 dark:border-gray-700 hover:border-gray-300'
                )}
              >
                <input
                  type="radio"
                  name="mode"
                  checked={mode === 'new-dashboard'}
                  onChange={() => setMode('new-dashboard')}
                  className="text-primary-600 focus:ring-primary-500"
                />
                <Plus className="w-5 h-5 text-gray-400" />
                <span className="text-sm text-gray-900 dark:text-gray-100">
                  {t('metrics.createNewDashboard', 'Create new dashboard')}
                </span>
              </label>
            )}

            {/* New project option */}
            <label
              className={cn(
                'flex items-center gap-3 p-3 border rounded-lg cursor-pointer transition-colors',
                mode === 'new-project'
                  ? 'border-primary-500 bg-primary-50 dark:bg-primary-900/20'
                  : 'border-gray-200 dark:border-gray-700 hover:border-gray-300'
              )}
            >
              <input
                type="radio"
                name="mode"
                checked={mode === 'new-project'}
                onChange={() => setMode('new-project')}
                className="text-primary-600 focus:ring-primary-500"
              />
              <Folder className="w-5 h-5 text-gray-400" />
              <span className="text-sm text-gray-900 dark:text-gray-100">
                {t('metrics.createNewProjectDashboard', 'Create new project & dashboard')}
              </span>
            </label>
          </div>

          {/* Existing dashboard selector */}
          {mode === 'existing' && projects.length > 0 && (
            <div className="space-y-3">
              {/* Project selector */}
              <div>
                <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                  {t('metrics.project', 'Project')}
                </label>
                <select
                  value={selectedProjectId || ''}
                  onChange={(e) => setSelectedProjectId(e.target.value)}
                  className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500"
                >
                  {projects.map((project) => (
                    <option key={project.id} value={project.id}>
                      {project.name}
                    </option>
                  ))}
                </select>
              </div>

              {/* Dashboard selector */}
              {dashboards.length > 0 && (
                <div>
                  <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                    {t('metrics.dashboard', 'Dashboard')}
                  </label>
                  <select
                    value={selectedDashboardId || ''}
                    onChange={(e) => setSelectedDashboardId(e.target.value)}
                    className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500"
                  >
                    {dashboards.map((dashboard) => (
                      <option key={dashboard.id} value={dashboard.id}>
                        {dashboard.title}
                      </option>
                    ))}
                  </select>
                </div>
              )}
            </div>
          )}

          {/* New dashboard name input */}
          {(mode === 'new-dashboard' || mode === 'new-project') && (
            <div className="space-y-3">
              {/* Project selector for new-dashboard mode */}
              {mode === 'new-dashboard' && projects.length > 0 && (
                <div>
                  <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                    {t('metrics.project', 'Project')}
                  </label>
                  <select
                    value={selectedProjectId || ''}
                    onChange={(e) => setSelectedProjectId(e.target.value)}
                    className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500"
                  >
                    {projects.map((project) => (
                      <option key={project.id} value={project.id}>
                        {project.name}
                      </option>
                    ))}
                  </select>
                </div>
              )}

              {/* New project name input */}
              {mode === 'new-project' && (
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
                    className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500"
                  />
                </div>
              )}

              {/* Dashboard name input */}
              <div>
                <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                  {t('metrics.newDashboardName', 'New Dashboard Name')} *
                </label>
                <input
                  type="text"
                  value={newDashboardName}
                  onChange={(e) => {
                    setNewDashboardName(e.target.value);
                    setError('');
                  }}
                  placeholder={t('metrics.dashboardNamePlaceholder', 'e.g., API Performance')}
                  className="w-full px-3 py-2 text-sm border border-gray-300 dark:border-gray-600 rounded-lg bg-white dark:bg-gray-900 text-gray-900 dark:text-gray-100 focus:outline-none focus:ring-2 focus:ring-primary-500"
                />
              </div>
            </div>
          )}

          {/* Error message */}
          {error && <p className="text-sm text-red-600 dark:text-red-400">{error}</p>}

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
              {t('metrics.clonePanel', 'Clone Panel')}
              <ChevronRight className="w-4 h-4" />
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}
