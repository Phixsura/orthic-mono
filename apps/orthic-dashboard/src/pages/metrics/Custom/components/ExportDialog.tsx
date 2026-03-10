/**
 * ExportDialog - Export dashboard to Grafana-compatible JSON with setup guide
 *
 * Provides:
 * 1. JSON export preview with copy/download
 * 2. Grafana setup guide for datasource configuration
 */

import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import {
  X,
  Download,
  FileJson,
  Check,
  AlertCircle,
  BookOpen,
  Copy,
  ExternalLink,
  Server,
  Database,
  Plug,
} from 'lucide-react';
import { cn } from '@/lib/utils';
import { useDashboardStore, selectDashboardById } from '@/stores/dashboard';

interface ExportDialogProps {
  isOpen: boolean;
  onClose: () => void;
  dashboardId: string | null;
}

type Tab = 'export' | 'guide';

export function ExportDialog({ isOpen, onClose, dashboardId }: ExportDialogProps) {
  const { t } = useTranslation();

  const dashboard = useDashboardStore(selectDashboardById(dashboardId ?? ''));
  const { exportToGrafanaJson } = useDashboardStore();

  const [activeTab, setActiveTab] = useState<Tab>('export');
  const [exportJson, setExportJson] = useState('');
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState('');

  // Reset state when dialog opens
  useEffect(() => {
    if (isOpen && dashboardId) {
      setActiveTab('export');
      setError('');
      setCopied(false);

      const grafanaJson = exportToGrafanaJson(dashboardId);
      if (grafanaJson) {
        setExportJson(JSON.stringify(grafanaJson, null, 2));
      }
    }
  }, [isOpen, dashboardId, exportToGrafanaJson]);

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(exportJson);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setError(t('metrics.copyFailed', 'Failed to copy to clipboard'));
    }
  };

  const handleDownload = () => {
    const blob = new Blob([exportJson], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${dashboard?.title ?? 'dashboard'}.json`;
    document.body.appendChild(a);
    a.click();
    document.body.removeChild(a);
    URL.revokeObjectURL(url);
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 backdrop-blur-sm">
      <div className="bg-white dark:bg-gray-800 rounded-xl shadow-2xl w-full max-w-3xl max-h-[85vh] flex flex-col animate-in fade-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between p-4 border-b border-gray-200 dark:border-gray-700">
          <div className="flex items-center gap-3">
            <div className="p-2 bg-primary-50 dark:bg-primary-900/30 rounded-lg">
              <Download className="w-5 h-5 text-primary-600 dark:text-primary-400" />
            </div>
            <h3 className="text-lg font-semibold text-gray-900 dark:text-gray-100">
              {t('metrics.exportToGrafana', 'Export to Grafana')}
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

        {/* Tabs */}
        <div role="tablist" className="flex border-b border-gray-200 dark:border-gray-700 px-4">
          <button
            role="tab"
            aria-selected={activeTab === 'export'}
            onClick={() => setActiveTab('export')}
            className={cn(
              'flex items-center gap-2 px-4 py-3 text-sm font-medium border-b-2 transition-colors',
              activeTab === 'export'
                ? 'text-primary-600 dark:text-primary-400 border-primary-600 dark:border-primary-400'
                : 'text-gray-500 dark:text-gray-400 border-transparent hover:text-gray-700 dark:hover:text-gray-300'
            )}
          >
            <FileJson className="w-4 h-4" />
            {t('metrics.jsonExport', 'JSON Export')}
          </button>
          <button
            role="tab"
            aria-selected={activeTab === 'guide'}
            onClick={() => setActiveTab('guide')}
            className={cn(
              'flex items-center gap-2 px-4 py-3 text-sm font-medium border-b-2 transition-colors',
              activeTab === 'guide'
                ? 'text-primary-600 dark:text-primary-400 border-primary-600 dark:border-primary-400'
                : 'text-gray-500 dark:text-gray-400 border-transparent hover:text-gray-700 dark:hover:text-gray-300'
            )}
          >
            <BookOpen className="w-4 h-4" />
            {t('metrics.setupGuide', 'Setup Guide')}
          </button>
        </div>

        {/* Content */}
        <div role="tabpanel" className="flex-1 overflow-auto p-4">
          {activeTab === 'export' ? (
            <div className="space-y-4">
              <p className="text-sm text-gray-600 dark:text-gray-400">
                {t(
                  'metrics.exportDescription',
                  'Export this dashboard as a Grafana-compatible JSON file. You can import it into Grafana or share it with others.'
                )}
              </p>

              {/* JSON preview */}
              <div className="relative">
                <textarea
                  value={exportJson}
                  readOnly
                  rows={18}
                  className="w-full px-3 py-2 text-sm font-mono border border-gray-300 dark:border-gray-600 rounded-lg bg-gray-50 dark:bg-gray-900 text-gray-900 dark:text-gray-100 resize-none"
                />
              </div>

              {error && (
                <div className="flex items-center gap-2 p-3 text-sm text-red-600 dark:text-red-400 bg-red-50 dark:bg-red-900/20 rounded-lg">
                  <AlertCircle className="w-4 h-4" />
                  {error}
                </div>
              )}
            </div>
          ) : (
            <div className="space-y-6">
              {/* Introduction */}
              <div className="p-4 bg-blue-50 dark:bg-blue-900/20 border border-blue-200 dark:border-blue-800 rounded-lg">
                <p className="text-sm text-blue-800 dark:text-blue-200">
                  {t(
                    'metrics.grafanaGuideIntro',
                    'To use this dashboard in Grafana, you need to configure a Prometheus datasource that connects to your Orthic metrics endpoint.'
                  )}
                </p>
              </div>

              {/* Step 1: Datasource Setup */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <div className="flex items-center justify-center w-6 h-6 rounded-full bg-primary-100 dark:bg-primary-900/50 text-primary-600 dark:text-primary-400 text-sm font-semibold">
                    1
                  </div>
                  <h4 className="font-semibold text-gray-900 dark:text-gray-100">
                    {t('metrics.stepAddDatasource', 'Add Prometheus Datasource')}
                  </h4>
                </div>
                <div className="ml-8 space-y-3">
                  <div className="flex items-start gap-3 p-3 bg-gray-50 dark:bg-gray-900 rounded-lg">
                    <Server className="w-5 h-5 text-gray-400 mt-0.5 flex-shrink-0" />
                    <div className="space-y-2 text-sm text-gray-600 dark:text-gray-400">
                      <p>{t('metrics.grafanaStep1a', '1. In Grafana, go to Configuration → Data Sources')}</p>
                      <p>{t('metrics.grafanaStep1b', '2. Click "Add data source" and select "Prometheus"')}</p>
                      <p>{t('metrics.grafanaStep1c', '3. Configure the connection URL:')}</p>
                      <code className="block px-3 py-2 bg-gray-100 dark:bg-gray-800 rounded text-gray-800 dark:text-gray-200 font-mono text-xs">
                        http://&lt;your-orthic-host&gt;:9090/metrics
                      </code>
                    </div>
                  </div>
                </div>
              </div>

              {/* Step 2: Datasource UID */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <div className="flex items-center justify-center w-6 h-6 rounded-full bg-primary-100 dark:bg-primary-900/50 text-primary-600 dark:text-primary-400 text-sm font-semibold">
                    2
                  </div>
                  <h4 className="font-semibold text-gray-900 dark:text-gray-100">
                    {t('metrics.stepConfigureUid', 'Configure Datasource UID')}
                  </h4>
                </div>
                <div className="ml-8 space-y-3">
                  <div className="flex items-start gap-3 p-3 bg-gray-50 dark:bg-gray-900 rounded-lg">
                    <Database className="w-5 h-5 text-gray-400 mt-0.5 flex-shrink-0" />
                    <div className="space-y-2 text-sm text-gray-600 dark:text-gray-400">
                      <p>{t('metrics.grafanaStep2a', 'The exported dashboard uses datasource UID:')}</p>
                      <div className="flex items-center gap-2">
                        <code className="px-3 py-2 bg-gray-100 dark:bg-gray-800 rounded text-gray-800 dark:text-gray-200 font-mono text-xs">
                          orthic-prometheus
                        </code>
                        <button
                          onClick={() => navigator.clipboard.writeText('orthic-prometheus')}
                          className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300 rounded"
                          title={t('common.copy')}
                        >
                          <Copy className="w-4 h-4" />
                        </button>
                      </div>
                      <p className="text-amber-600 dark:text-amber-400">
                        {t(
                          'metrics.grafanaStep2b',
                          '⚠️ You must set this UID when creating the datasource, or update it in the JSON before importing.'
                        )}
                      </p>
                      <p>{t('metrics.grafanaStep2c', 'To set the UID in Grafana:')}</p>
                      <ol className="list-decimal list-inside space-y-1 ml-2">
                        <li>{t('metrics.grafanaStep2d', 'Open the Prometheus datasource settings')}</li>
                        <li>{t('metrics.grafanaStep2e', 'Scroll to the bottom and expand "Misc" or "Settings"')}</li>
                        <li>{t('metrics.grafanaStep2f', 'Set the UID to: orthic-prometheus')}</li>
                      </ol>
                    </div>
                  </div>
                </div>
              </div>

              {/* Step 3: Import Dashboard */}
              <div className="space-y-3">
                <div className="flex items-center gap-2">
                  <div className="flex items-center justify-center w-6 h-6 rounded-full bg-primary-100 dark:bg-primary-900/50 text-primary-600 dark:text-primary-400 text-sm font-semibold">
                    3
                  </div>
                  <h4 className="font-semibold text-gray-900 dark:text-gray-100">
                    {t('metrics.stepImportDashboard', 'Import Dashboard')}
                  </h4>
                </div>
                <div className="ml-8 space-y-3">
                  <div className="flex items-start gap-3 p-3 bg-gray-50 dark:bg-gray-900 rounded-lg">
                    <Plug className="w-5 h-5 text-gray-400 mt-0.5 flex-shrink-0" />
                    <div className="space-y-2 text-sm text-gray-600 dark:text-gray-400">
                      <p>{t('metrics.grafanaStep3a', '1. Go to Dashboards → Import')}</p>
                      <p>{t('metrics.grafanaStep3b', '2. Paste the JSON from the "JSON Export" tab or upload the downloaded file')}</p>
                      <p>{t('metrics.grafanaStep3c', '3. Select the Prometheus datasource you configured')}</p>
                      <p>{t('metrics.grafanaStep3d', '4. Click "Import" to finish')}</p>
                    </div>
                  </div>
                </div>
              </div>

              {/* Additional Resources */}
              <div className="p-4 bg-gray-50 dark:bg-gray-900 border border-gray-200 dark:border-gray-700 rounded-lg">
                <h4 className="font-medium text-gray-900 dark:text-gray-100 mb-2 flex items-center gap-2">
                  <ExternalLink className="w-4 h-4" />
                  {t('metrics.additionalResources', 'Additional Resources')}
                </h4>
                <ul className="space-y-2 text-sm">
                  <li>
                    <a
                      href="https://grafana.com/docs/grafana/latest/datasources/prometheus/"
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-primary-600 dark:text-primary-400 hover:underline"
                    >
                      {t('metrics.grafanaPrometheusDocs', 'Grafana Prometheus Datasource Documentation')}
                    </a>
                  </li>
                  <li>
                    <a
                      href="https://grafana.com/docs/grafana/latest/dashboards/manage-dashboards/#import-a-dashboard"
                      target="_blank"
                      rel="noopener noreferrer"
                      className="text-primary-600 dark:text-primary-400 hover:underline"
                    >
                      {t('metrics.grafanaImportDocs', 'Grafana Dashboard Import Guide')}
                    </a>
                  </li>
                </ul>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex justify-end gap-3 p-4 border-t border-gray-200 dark:border-gray-700">
          <button
            onClick={onClose}
            className="px-4 py-2 text-sm font-medium text-gray-700 dark:text-gray-300 bg-white dark:bg-gray-700 border border-gray-300 dark:border-gray-600 rounded-lg hover:bg-gray-50 dark:hover:bg-gray-600 transition-colors"
          >
            {t('common.close', 'Close')}
          </button>
          {activeTab === 'export' && (
            <>
              <button
                onClick={handleCopy}
                className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-gray-700 dark:text-gray-300 bg-white dark:bg-gray-700 border border-gray-300 dark:border-gray-600 rounded-lg hover:bg-gray-50 dark:hover:bg-gray-600 transition-colors"
              >
                {copied ? <Check className="w-4 h-4" /> : <Copy className="w-4 h-4" />}
                {copied ? t('metrics.copied', 'Copied!') : t('metrics.copyJson', 'Copy JSON')}
              </button>
              <button
                onClick={handleDownload}
                className="flex items-center gap-2 px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700 transition-colors"
              >
                <Download className="w-4 h-4" />
                {t('metrics.download', 'Download')}
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
