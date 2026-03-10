/**
 * DashboardList - Display dashboards within a project
 *
 * Features:
 * - Grid view (default) - card layout
 * - List view - table layout
 * - View toggle persisted in localStorage
 */

import { useState, useEffect } from 'react';
import { useNavigate, useParams, Link } from 'react-router-dom';
import { useTranslation } from 'react-i18next';
import {
  ArrowLeft,
  LayoutDashboard,
  Plus,
  MoreVertical,
  Pencil,
  Trash2,
  Copy,
  Download,
  Clock,
  LayoutGrid,
  List,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import {
  useDashboardStore,
  selectProjectById,
  selectDashboardsByProject,
} from '@/stores/dashboard';
import { CreateDashboardDialog } from './components/CreateDashboardDialog';
import { ExportDialog } from './components/ExportDialog';
import { ConfirmDialog } from '@/components/ConfirmDialog';

export function DashboardList() {
  const { t } = useTranslation();
  const navigate = useNavigate();
  const { projectId } = useParams<{ projectId: string }>();

  // Store
  const project = useDashboardStore(selectProjectById(projectId ?? ''));
  const dashboards = useDashboardStore(selectDashboardsByProject(projectId ?? ''));
  const { deleteDashboard, duplicateDashboard, fetchDashboards } = useDashboardStore();

  // Fetch dashboards for this project on mount (with caching)
  useEffect(() => {
    if (projectId) {
      // Only fetch if we don't have dashboards for this project cached
      if (dashboards.length === 0) {
        fetchDashboards(projectId);
      }
    }
  }, [projectId]);

  // Dialog state
  const [showCreateDialog, setShowCreateDialog] = useState(false);
  const [showExportDialog, setShowExportDialog] = useState(false);
  const [exportDashboardId, setExportDashboardId] = useState<string | null>(null);
  const [editingDashboard, setEditingDashboard] = useState<string | null>(null);
  const [menuOpen, setMenuOpen] = useState<string | null>(null);

  // View mode state (persisted)
  const [viewMode, setViewMode] = useState<'grid' | 'list'>(() => {
    const saved = localStorage.getItem('dashboard-view-mode');
    return (saved as 'grid' | 'list') || 'grid';
  });

  // Confirm dialog state
  const [confirmDialog, setConfirmDialog] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', onConfirm: () => {} });

  const handleViewModeChange = (mode: 'grid' | 'list') => {
    setViewMode(mode);
    localStorage.setItem('dashboard-view-mode', mode);
  };

  if (!projectId || !project) {
    return (
      <div className="p-6 text-center">
        <p className="text-gray-500 dark:text-gray-400">
          {t('metrics.projectNotFound', 'Project not found')}
        </p>
        <Link to="/metrics/custom" className="text-primary-600 hover:underline mt-2 inline-block">
          {t('metrics.backToProjects', 'Back to projects')}
        </Link>
      </div>
    );
  }

  const handleDashboardClick = (dashboardId: string) => {
    navigate(`/metrics/custom/${projectId}/${dashboardId}`);
  };

  const handleDeleteDashboard = (dashboardId: string) => {
    setConfirmDialog({
      isOpen: true,
      title: t('metrics.deleteDashboard', 'Delete Dashboard'),
      message: t('metrics.confirmDeleteDashboard', 'Are you sure you want to delete this dashboard?'),
      onConfirm: () => {
        deleteDashboard(dashboardId);
        setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
      },
    });
    setMenuOpen(null);
  };

  const handleDuplicateDashboard = async (dashboardId: string) => {
    await duplicateDashboard(dashboardId);
    setMenuOpen(null);
  };

  const handleExportDashboard = (dashboardId: string) => {
    setExportDashboardId(dashboardId);
    setShowExportDialog(true);
    setMenuOpen(null);
  };

  return (
    <div className="p-6">
      {/* Header with breadcrumb */}
      <div className="mb-6">
        <Link
          to="/metrics/custom"
          className="flex items-center gap-1 text-sm text-gray-500 dark:text-gray-400 hover:text-gray-700 dark:hover:text-gray-300 mb-2"
        >
          <ArrowLeft className="w-4 h-4" />
          {t('metrics.backToProjects', 'Back to projects')}
        </Link>
        <div className="flex items-center justify-between">
          <div>
            <h1 className="text-2xl font-bold text-gray-900 dark:text-gray-100">
              {project.name}
            </h1>
            {project.description && (
              <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
                {project.description}
              </p>
            )}
          </div>
          <div className="flex items-center gap-2">
            {/* View mode toggle */}
            <div className="flex items-center border border-gray-200 dark:border-gray-700 rounded-lg p-0.5">
              <button
                onClick={() => handleViewModeChange('grid')}
                className={cn(
                  'p-1.5 rounded-md transition-colors',
                  viewMode === 'grid'
                    ? 'bg-gray-100 dark:bg-gray-700 text-gray-900 dark:text-gray-100'
                    : 'text-gray-400 hover:text-gray-600 dark:hover:text-gray-300'
                )}
                title={t('metrics.gridView', 'Grid view')}
              >
                <LayoutGrid className="w-4 h-4" />
              </button>
              <button
                onClick={() => handleViewModeChange('list')}
                className={cn(
                  'p-1.5 rounded-md transition-colors',
                  viewMode === 'list'
                    ? 'bg-gray-100 dark:bg-gray-700 text-gray-900 dark:text-gray-100'
                    : 'text-gray-400 hover:text-gray-600 dark:hover:text-gray-300'
                )}
                title={t('metrics.listView', 'List view')}
              >
                <List className="w-4 h-4" />
              </button>
            </div>

            <button
              onClick={() => setShowCreateDialog(true)}
              className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
            >
              <Plus className="w-4 h-4" />
              {t('metrics.newDashboard', 'New Dashboard')}
            </button>
          </div>
        </div>
      </div>

      {/* Dashboard list/grid */}
      {dashboards.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-16 bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700">
          <LayoutDashboard className="w-16 h-16 text-gray-300 dark:text-gray-600 mb-4" />
          <h3 className="text-lg font-medium text-gray-900 dark:text-gray-100 mb-2">
            {t('metrics.noDashboards', 'No dashboards yet')}
          </h3>
          <p className="text-sm text-gray-500 dark:text-gray-400 mb-6 text-center max-w-md">
            {t('metrics.noDashboardsDescription', 'Create a dashboard to start building your custom monitoring panels.')}
          </p>
          <button
            onClick={() => setShowCreateDialog(true)}
            className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
          >
            <Plus className="w-4 h-4" />
            {t('metrics.createDashboard', 'Create Dashboard')}
          </button>
        </div>
      ) : viewMode === 'grid' ? (
        /* Grid View */
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4 gap-4">
          {dashboards.map((dashboard) => (
            <div
              key={dashboard.id}
              className="group relative bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700 hover:border-primary-300 dark:hover:border-primary-600 hover:shadow-md transition-all cursor-pointer"
              onClick={() => handleDashboardClick(dashboard.id)}
            >
              <div className="p-5">
                <div className="flex items-start justify-between mb-3">
                  <div className="p-2 bg-indigo-50 dark:bg-indigo-900/30 rounded-lg">
                    <LayoutDashboard className="w-6 h-6 text-indigo-600 dark:text-indigo-400" />
                  </div>
                  <div className="relative">
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        setMenuOpen(menuOpen === dashboard.id ? null : dashboard.id);
                      }}
                      className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded opacity-0 group-hover:opacity-100 transition-opacity"
                      title={t('common.moreOptions')}
                    >
                      <MoreVertical className="w-4 h-4" />
                    </button>
                    {menuOpen === dashboard.id && (
                      <>
                        <div className="fixed inset-0 z-10" onClick={(e) => { e.stopPropagation(); setMenuOpen(null); }} />
                        <div
                          className="absolute right-0 top-full mt-1 z-20 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700 py-1 min-w-[140px]"
                          onKeyDown={(e) => { if (e.key === 'Escape') setMenuOpen(null); }}
                        >
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              setEditingDashboard(dashboard.id);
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
                              handleDuplicateDashboard(dashboard.id);
                            }}
                            className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                          >
                            <Copy className="w-4 h-4" />
                            {t('common.duplicate', 'Duplicate')}
                          </button>
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              handleExportDashboard(dashboard.id);
                            }}
                            className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                          >
                            <Download className="w-4 h-4" />
                            {t('metrics.export', 'Export')}
                          </button>
                          <hr className="my-1 border-gray-200 dark:border-gray-700" />
                          <button
                            onClick={(e) => {
                              e.stopPropagation();
                              handleDeleteDashboard(dashboard.id);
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
                  {dashboard.title}
                </h3>
                {dashboard.description && (
                  <p className="text-sm text-gray-500 dark:text-gray-400 mb-3 line-clamp-2">
                    {dashboard.description}
                  </p>
                )}
                <div className="flex items-center justify-between text-xs text-gray-400 dark:text-gray-500">
                  <span className="flex items-center gap-1">
                    <LayoutDashboard className="w-3 h-3" />
                    {t('metrics.panelCount', { count: dashboard.elements.filter((el) => el.type === 'panel').length })}
                  </span>
                  <span className="flex items-center gap-1">
                    <Clock className="w-3 h-3" />
                    {new Date(dashboard.updatedAt).toLocaleDateString()}
                  </span>
                </div>
              </div>
            </div>
          ))}

          {/* Add dashboard card */}
          <button
            onClick={() => setShowCreateDialog(true)}
            className="flex flex-col items-center justify-center p-8 bg-white dark:bg-gray-800 rounded-xl border-2 border-dashed border-gray-300 dark:border-gray-600 hover:border-primary-400 dark:hover:border-primary-500 hover:bg-primary-50 dark:hover:bg-primary-900/10 transition-all"
          >
            <Plus className="w-8 h-8 text-gray-400 dark:text-gray-500 mb-2" />
            <span className="text-sm font-medium text-gray-600 dark:text-gray-400">
              {t('metrics.newDashboard', 'New Dashboard')}
            </span>
          </button>
        </div>
      ) : (
        /* List View */
        <div className="bg-white dark:bg-gray-800 rounded-xl border border-gray-200 dark:border-gray-700 overflow-hidden">
          <table className="w-full">
            <thead className="bg-gray-50 dark:bg-gray-700/50">
              <tr>
                <th className="px-4 py-3 text-left text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                  {t('metrics.name', 'Name')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                  {t('metrics.description', 'Description')}
                </th>
                <th className="px-4 py-3 text-center text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                  {t('metrics.panels', 'Panels')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                  {t('metrics.lastUpdated', 'Last Updated')}
                </th>
                <th className="px-4 py-3 text-right text-xs font-medium text-gray-500 dark:text-gray-400 uppercase tracking-wider">
                  {t('common.actions', 'Actions')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-gray-200 dark:divide-gray-700">
              {dashboards.map((dashboard) => (
                <tr
                  key={dashboard.id}
                  className="hover:bg-gray-50 dark:hover:bg-gray-700/30 cursor-pointer transition-colors"
                  onClick={() => handleDashboardClick(dashboard.id)}
                >
                  <td className="px-4 py-4">
                    <div className="flex items-center gap-3">
                      <div className="p-1.5 bg-indigo-50 dark:bg-indigo-900/30 rounded-lg">
                        <LayoutDashboard className="w-4 h-4 text-indigo-600 dark:text-indigo-400" />
                      </div>
                      <span className="font-medium text-gray-900 dark:text-gray-100">
                        {dashboard.title}
                      </span>
                    </div>
                  </td>
                  <td className="px-4 py-4">
                    <span className="text-sm text-gray-500 dark:text-gray-400 line-clamp-1">
                      {dashboard.description || '-'}
                    </span>
                  </td>
                  <td className="px-4 py-4 text-center">
                    <span className="text-sm text-gray-600 dark:text-gray-300">
                      {dashboard.elements.filter((el) => el.type === 'panel').length}
                    </span>
                  </td>
                  <td className="px-4 py-4">
                    <span className="text-sm text-gray-500 dark:text-gray-400">
                      {new Date(dashboard.updatedAt).toLocaleDateString()}
                    </span>
                  </td>
                  <td className="px-4 py-4 text-right">
                    <div className="relative inline-block">
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          setMenuOpen(menuOpen === dashboard.id ? null : dashboard.id);
                        }}
                        className="p-1.5 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded hover:bg-gray-100 dark:hover:bg-gray-600"
                      >
                        <MoreVertical className="w-4 h-4" />
                      </button>
                      {menuOpen === dashboard.id && (
                        <>
                          <div className="fixed inset-0 z-10" onClick={(e) => { e.stopPropagation(); setMenuOpen(null); }} />
                          <div
                            className="absolute right-0 top-full mt-1 z-20 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700 py-1 min-w-[140px]"
                            onKeyDown={(e) => { if (e.key === 'Escape') setMenuOpen(null); }}
                          >
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                setEditingDashboard(dashboard.id);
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
                                handleDuplicateDashboard(dashboard.id);
                              }}
                              className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                            >
                              <Copy className="w-4 h-4" />
                              {t('common.duplicate', 'Duplicate')}
                            </button>
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                handleExportDashboard(dashboard.id);
                              }}
                              className="w-full flex items-center gap-2 px-3 py-2 text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700"
                            >
                              <Download className="w-4 h-4" />
                              {t('metrics.export', 'Export')}
                            </button>
                            <hr className="my-1 border-gray-200 dark:border-gray-700" />
                            <button
                              onClick={(e) => {
                                e.stopPropagation();
                                handleDeleteDashboard(dashboard.id);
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
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {/* Dialogs */}
      <CreateDashboardDialog
        isOpen={showCreateDialog}
        onClose={() => {
          setShowCreateDialog(false);
          setEditingDashboard(null);
        }}
        projectId={projectId}
        editingDashboardId={editingDashboard}
      />

      <ExportDialog
        isOpen={showExportDialog}
        onClose={() => {
          setShowExportDialog(false);
          setExportDashboardId(null);
        }}
        dashboardId={exportDashboardId}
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
