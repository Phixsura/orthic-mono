/**
 * DashboardList - List and manage custom dashboards
 */

import { useState, useCallback, memo } from 'react';
import { useTranslation } from 'react-i18next';
import toast from 'react-hot-toast';
import {
  Plus,
  LayoutDashboard,
  Copy,
  Trash2,
  Download,
  Upload,
  Clock,
  MoreVertical,
  Edit2,
} from 'lucide-react';
import { useDashboardStore } from '@/stores/dashboard';
import { Dashboard } from '@/types/dashboard';
import { ConfirmDialog } from '@/components/ConfirmDialog';

interface DashboardListProps {
  onSelectDashboard: (id: string) => void;
}

export function DashboardList({ onSelectDashboard }: DashboardListProps) {
  const { t } = useTranslation();
  const { dashboards, createDashboard, deleteDashboard, duplicateDashboard, importDashboard, exportDashboard } = useDashboardStore();
  const [showCreateModal, setShowCreateModal] = useState(false);
  const [newDashboardTitle, setNewDashboardTitle] = useState('');
  const [menuOpenId, setMenuOpenId] = useState<string | null>(null);
  const [confirmDialog, setConfirmDialog] = useState<{
    isOpen: boolean;
    title: string;
    message: string;
    onConfirm: () => void;
  }>({ isOpen: false, title: '', message: '', onConfirm: () => {} });

  const handleCreate = () => {
    if (newDashboardTitle.trim()) {
      const dashboard = createDashboard(newDashboardTitle.trim());
      setNewDashboardTitle('');
      setShowCreateModal(false);
      onSelectDashboard(dashboard.id);
    }
  };

  const handleDuplicate = async (id: string) => {
    const newDashboard = await duplicateDashboard(id);
    if (newDashboard) {
      onSelectDashboard(newDashboard.id);
    }
    setMenuOpenId(null);
  };

  const handleDelete = useCallback((id: string) => {
    setConfirmDialog({
      isOpen: true,
      title: t('dashboard.list.deleteDashboard'),
      message: t('dashboard.list.deleteConfirm'),
      onConfirm: () => {
        deleteDashboard(id);
        setConfirmDialog((prev) => ({ ...prev, isOpen: false }));
      },
    });
    setMenuOpenId(null);
  }, [deleteDashboard]);

  const handleExport = (id: string) => {
    const json = exportDashboard(id);
    if (json) {
      const blob = new Blob([json], { type: 'application/json' });
      const url = URL.createObjectURL(blob);
      const a = document.createElement('a');
      a.href = url;
      a.download = `dashboard-${id}.json`;
      a.click();
      URL.revokeObjectURL(url);
    }
    setMenuOpenId(null);
  };

  const handleImport = () => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = '.json';
    input.onchange = async (e) => {
      const file = (e.target as HTMLInputElement).files?.[0];
      if (file) {
        const text = await file.text();
        const dashboard = importDashboard(text);
        if (dashboard) {
          onSelectDashboard(dashboard.id);
        } else {
          toast.error(t('dashboard.list.importFailed'));
        }
      }
    };
    input.click();
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div>
          <h2 className="text-2xl font-bold text-gray-900 dark:text-white">{t('dashboard.list.dashboards')}</h2>
          <p className="mt-1 text-sm text-gray-500 dark:text-gray-400">
            {t('dashboard.list.subtitle')}
          </p>
        </div>
        <div className="flex gap-2">
          <button
            onClick={handleImport}
            className="inline-flex items-center gap-2 px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-lg hover:bg-gray-50 dark:bg-gray-800 dark:text-gray-300 dark:border-gray-600 dark:hover:bg-gray-700"
          >
            <Upload className="w-4 h-4" />
            {t('dashboard.list.import')}
          </button>
          <button
            onClick={() => setShowCreateModal(true)}
            className="inline-flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700"
          >
            <Plus className="w-4 h-4" />
            {t('dashboard.list.newDashboard')}
          </button>
        </div>
      </div>

      {/* Dashboard Grid */}
      {dashboards.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-16 bg-white dark:bg-gray-800 rounded-lg border border-gray-200 dark:border-gray-700">
          <LayoutDashboard className="w-12 h-12 text-gray-400 mb-4" />
          <h3 className="text-lg font-medium text-gray-900 dark:text-white mb-2">
            {t('dashboard.list.noDashboards')}
          </h3>
          <p className="text-sm text-gray-500 dark:text-gray-400 mb-4">
            {t('dashboard.list.createFirstDashboard')}
          </p>
          <button
            onClick={() => setShowCreateModal(true)}
            className="inline-flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700"
          >
            <Plus className="w-4 h-4" />
            {t('dashboard.list.createDashboard')}
          </button>
        </div>
      ) : (
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
          {dashboards.map((dashboard) => (
            <DashboardCard
              key={dashboard.id}
              dashboard={dashboard}
              onClick={() => onSelectDashboard(dashboard.id)}
              menuOpen={menuOpenId === dashboard.id}
              onMenuToggle={() => setMenuOpenId(menuOpenId === dashboard.id ? null : dashboard.id)}
              onDuplicate={() => handleDuplicate(dashboard.id)}
              onDelete={() => handleDelete(dashboard.id)}
              onExport={() => handleExport(dashboard.id)}
            />
          ))}
        </div>
      )}

      {/* Create Modal */}
      {showCreateModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
          <div className="bg-white dark:bg-gray-800 rounded-lg shadow-xl p-6 w-full max-w-md mx-4">
            <h3 className="text-lg font-semibold text-gray-900 dark:text-white mb-4">
              {t('dashboard.list.createNewDashboard')}
            </h3>
            <input
              type="text"
              value={newDashboardTitle}
              onChange={(e) => setNewDashboardTitle(e.target.value)}
              placeholder={t('dashboard.list.dashboardTitle')}
              className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
              autoFocus
              onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
            />
            <div className="flex justify-end gap-2 mt-4">
              <button
                onClick={() => {
                  setShowCreateModal(false);
                  setNewDashboardTitle('');
                }}
                className="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-lg hover:bg-gray-50 dark:bg-gray-700 dark:text-gray-300 dark:border-gray-600 dark:hover:bg-gray-600"
              >
                {t('common.cancel')}
              </button>
              <button
                onClick={handleCreate}
                disabled={!newDashboardTitle.trim()}
                className="px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 disabled:opacity-50 disabled:cursor-not-allowed"
              >
                {t('common.create')}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Confirm Dialog */}
      <ConfirmDialog
        isOpen={confirmDialog.isOpen}
        onClose={() => setConfirmDialog((prev) => ({ ...prev, isOpen: false }))}
        onConfirm={confirmDialog.onConfirm}
        title={confirmDialog.title}
        message={confirmDialog.message}
        confirmText="Delete"
        variant="danger"
      />
    </div>
  );
}

interface DashboardCardProps {
  dashboard: Dashboard;
  onClick: () => void;
  menuOpen: boolean;
  onMenuToggle: () => void;
  onDuplicate: () => void;
  onDelete: () => void;
  onExport: () => void;
}

const DashboardCard = memo(function DashboardCard({
  dashboard,
  onClick,
  menuOpen,
  onMenuToggle,
  onDuplicate,
  onDelete,
  onExport,
}: DashboardCardProps) {
  const { t } = useTranslation();
  const formatDate = (dateStr: string) => {
    return new Date(dateStr).toLocaleDateString(undefined, {
      month: 'short',
      day: 'numeric',
    });
  };

  return (
    <div className="relative group">
      <div
        onClick={onClick}
        className="p-4 bg-white dark:bg-gray-800 rounded-lg border border-gray-200 dark:border-gray-700 hover:border-primary-500 dark:hover:border-primary-500 cursor-pointer transition-colors"
      >
        <div className="flex items-start justify-between">
          <div className="flex-1 min-w-0">
            <h3 className="text-base font-medium text-gray-900 dark:text-white truncate">
              {dashboard.title}
            </h3>
            {dashboard.description && (
              <p className="mt-1 text-sm text-gray-500 dark:text-gray-400 line-clamp-2">
                {dashboard.description}
              </p>
            )}
          </div>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onMenuToggle();
            }}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 opacity-0 group-hover:opacity-100 transition-opacity"
          >
            <MoreVertical className="w-4 h-4" />
          </button>
        </div>

        <div className="mt-4 flex items-center gap-4 text-xs text-gray-500 dark:text-gray-400">
          <div className="flex items-center gap-1">
            <LayoutDashboard className="w-3.5 h-3.5" />
            <span>{t('dashboard.list.panelsNum', { num: dashboard.panels.length })}</span>
          </div>
          <div className="flex items-center gap-1">
            <Clock className="w-3.5 h-3.5" />
            <span>{formatDate(dashboard.updatedAt)}</span>
          </div>
        </div>

        {dashboard.tags && dashboard.tags.length > 0 && (
          <div className="mt-3 flex flex-wrap gap-1">
            {dashboard.tags.slice(0, 3).map((tag) => (
              <span
                key={tag}
                className="px-2 py-0.5 text-xs font-medium bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-300 rounded"
              >
                {tag}
              </span>
            ))}
            {dashboard.tags.length > 3 && (
              <span className="px-2 py-0.5 text-xs text-gray-500 dark:text-gray-400">
                +{dashboard.tags.length - 3}
              </span>
            )}
          </div>
        )}
      </div>

      {/* Dropdown Menu */}
      {menuOpen && (
        <div className="absolute right-2 top-12 z-10 w-40 bg-white dark:bg-gray-800 rounded-lg shadow-lg border border-gray-200 dark:border-gray-700 py-1">
          <button
            onClick={(e) => {
              e.stopPropagation();
              onClick();
            }}
            className="w-full px-3 py-2 text-left text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700 flex items-center gap-2"
          >
            <Edit2 className="w-4 h-4" />
            {t('common.edit')}
          </button>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onDuplicate();
            }}
            className="w-full px-3 py-2 text-left text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700 flex items-center gap-2"
          >
            <Copy className="w-4 h-4" />
            {t('dashboard.list.duplicate')}
          </button>
          <button
            onClick={(e) => {
              e.stopPropagation();
              onExport();
            }}
            className="w-full px-3 py-2 text-left text-sm text-gray-700 dark:text-gray-300 hover:bg-gray-100 dark:hover:bg-gray-700 flex items-center gap-2"
          >
            <Download className="w-4 h-4" />
            {t('common.export')}
          </button>
          <hr className="my-1 border-gray-200 dark:border-gray-700" />
          <button
            onClick={(e) => {
              e.stopPropagation();
              onDelete();
            }}
            className="w-full px-3 py-2 text-left text-sm text-red-600 dark:text-red-400 hover:bg-red-50 dark:hover:bg-red-900/20 flex items-center gap-2"
          >
            <Trash2 className="w-4 h-4" />
            {t('common.delete')}
          </button>
        </div>
      )}
    </div>
  );
});
