/**
 * ProjectList - Display and manage project folders
 *
 * Projects are top-level folders that contain dashboards.
 * Single-level hierarchy: Project -> Dashboards (no nested folders)
 */

import { useState, useEffect } from 'react';
import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import {
  FolderPlus,
  Folder,
  Plus,
  MoreVertical,
  Pencil,
  Trash2,
} from 'lucide-react';
import { useDashboardStore, selectProjects } from '@/stores/dashboard';
import { CreateProjectDialog } from './components/CreateProjectDialog';
import { ConfirmDialog } from '@/components/ConfirmDialog';

export function ProjectList() {
  const { t } = useTranslation();
  const navigate = useNavigate();

  // Store
  const projects = useDashboardStore(selectProjects);
  const { deleteProject, getDashboardsByProject, fetchProjects, fetchDashboards, isLoading } = useDashboardStore();

  // Fetch projects and dashboards on mount
  useEffect(() => {
    const loadData = async () => {
      await fetchProjects();
      // Also fetch all dashboards to get accurate counts per project
      await fetchDashboards();
    };
    loadData();
  }, [fetchProjects, fetchDashboards]);

  // Dialog state
  const [showCreateDialog, setShowCreateDialog] = useState(false);
  const [editingProject, setEditingProject] = useState<string | null>(null);
  const [menuOpen, setMenuOpen] = useState<string | null>(null);
  const [confirmDialog, setConfirmDialog] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', onConfirm: () => {} });

  const handleProjectClick = (projectId: string) => {
    navigate(`/metrics/custom/${projectId}`);
  };

  const handleDeleteProject = (projectId: string) => {
    setConfirmDialog({
      isOpen: true,
      title: t('metrics.deleteProject', 'Delete Project'),
      message: t('metrics.confirmDeleteProject', 'Are you sure you want to delete this project? All dashboards within it will also be deleted.'),
      onConfirm: () => {
        deleteProject(projectId);
        setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
      },
    });
    setMenuOpen(null);
  };

  return (
    <div className="p-6">
      {/* Header */}
      <div className="flex items-center justify-between mb-6">
        <div>
          <h1 className="text-2xl font-bold text-gray-900 dark:text-gray-100">
            {t('metrics.customDashboards', 'Custom Dashboards')}
          </h1>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            {t('metrics.customDashboardsDescription', 'Create and organize your custom monitoring dashboards')}
          </p>
        </div>
        <button
          onClick={() => setShowCreateDialog(true)}
          className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
        >
          <Plus className="w-4 h-4" />
          {t('metrics.newProject', 'New Project')}
        </button>
      </div>

      {/* Loading state */}
      {isLoading ? (
        <div className="flex items-center justify-center py-16">
          <div className="animate-spin rounded-full h-8 w-8 border-b-2 border-primary-600"></div>
        </div>
      ) : projects.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-16 bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700">
          <FolderPlus className="w-16 h-16 text-gray-300 dark:text-gray-600 mb-4" />
          <h3 className="text-lg font-medium text-gray-900 dark:text-gray-100 mb-2">
            {t('metrics.noProjects', 'No projects yet')}
          </h3>
          <p className="text-sm text-gray-500 dark:text-gray-400 mb-6 text-center max-w-md">
            {t('metrics.noProjectsDescription', 'Create a project folder to organize your custom dashboards.')}
          </p>
          <button
            onClick={() => setShowCreateDialog(true)}
            className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
          >
            <Plus className="w-4 h-4" />
            {t('metrics.createProject', 'Create Project')}
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
          {projects.map((project) => {
            const dashboardCount = getDashboardsByProject(project.id).length;
            return (
              <div
                key={project.id}
                className="group relative bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700 hover:border-primary-300 dark:hover:border-primary-600 hover:shadow-md transition-all cursor-pointer"
                onClick={() => handleProjectClick(project.id)}
              >
                <div className="p-5">
                  <div className="flex items-start justify-between mb-3">
                    <div className="p-2 bg-primary-50 dark:bg-primary-900/30 rounded-lg">
                      <Folder className="w-6 h-6 text-primary-600 dark:text-primary-400" />
                    </div>
                    <div className="relative">
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          setMenuOpen(menuOpen === project.id ? null : project.id);
                        }}
                        className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded opacity-0 group-hover:opacity-100 transition-opacity"
                        title={t('common.moreOptions')}
                      >
                        <MoreVertical className="w-4 h-4" />
                      </button>
                      {menuOpen === project.id && (
                        <>
                          <div className="fixed inset-0 z-10" onClick={(e) => { e.stopPropagation(); setMenuOpen(null); }} />
                          <div
                            className="absolute right-0 top-full mt-1 z-20 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700 py-1 min-w-[120px]"
                            onKeyDown={(e) => { if (e.key === 'Escape') setMenuOpen(null); }}
                          >
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                setEditingProject(project.id);
                                setShowCreateDialog(true);
                                setMenuOpen(null);
                              }}
                              className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                            >
                              <Pencil className="w-4 h-4" />
                              {t('common.edit', 'Edit')}
                            </button>
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                handleDeleteProject(project.id);
                              }}
                              className="w-full flex items-center gap-2 px-3 py-2 text-sm text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20"
                            >
                              <Trash2 className="w-4 h-4" />
                              {t('common.delete', 'Delete')}
                            </button>
                          </div>
                        </>
                      )}
                    </div>
                  </div>
                  <h3 className="font-semibold text-gray-900 dark:text-gray-100 mb-1 truncate">
                    {project.name}
                  </h3>
                  {project.description && (
                    <p className="text-sm text-gray-500 dark:text-gray-400 mb-3 line-clamp-2">
                      {project.description}
                    </p>
                  )}
                  <div className="flex items-center justify-between text-xs text-gray-400 dark:text-gray-500">
                    <span>
                      {t('metrics.dashboardCount', { count: dashboardCount })}
                    </span>
                    <span>
                      {new Date(project.updatedAt).toLocaleDateString()}
                    </span>
                  </div>
                </div>
              </div>
            );
          })}

          {/* Add project card */}
          <button
            onClick={() => setShowCreateDialog(true)}
            className="flex flex-col items-center justify-center p-8 bg-white dark:bg-gray-800 rounded-xl border-2 border-dashed border-gray-300 dark:border-gray-600 hover:border-primary-400 dark:hover:border-primary-500 hover:bg-primary-50 dark:hover:bg-primary-900/10 transition-all"
          >
            <Plus className="w-8 h-8 text-gray-400 dark:text-gray-500 mb-2" />
            <span className="text-sm font-medium text-gray-600 dark:text-gray-400">
              {t('metrics.newProject', 'New Project')}
            </span>
          </button>
        </div>
      )}

      {/* Dialogs */}
      <CreateProjectDialog
        isOpen={showCreateDialog}
        onClose={() => {
          setShowCreateDialog(false);
          setEditingProject(null);
        }}
        editingProjectId={editingProject}
      />

      <ConfirmDialog
        isOpen={confirmDialog.isOpen}
        onClose={() => setConfirmDialog((prev) => ({ ...prev, isOpen: false }))}
        onConfirm={confirmDialog.onConfirm}
        title={confirmDialog.title}
        message={confirmDialog.message}
        confirmText={t('common.delete', 'Delete')}
        variant="danger"
      />
    </div>
  );
}
