/**
 * PanelConfigModal - Configure panel settings, queries, and visualization options
 */

import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { X, Plus, Settings, Database, Palette } from 'lucide-react';
import { MetricSelector } from './MetricSelector';
import { QueryBuilder } from './QueryBuilder';
import type { Panel, PanelQuery, PanelOptions, TimeSeriesOptions, PieOptions, GaugeOptions, StatOptions, TextOptions } from '@/types/dashboard';
import { createPanelQuery, createDefaultTimeSeriesOptions, createDefaultPieOptions, createDefaultGaugeOptions, createDefaultStatOptions, createDefaultTextOptions } from '@/types/dashboard';
import { getDefaultAggregation } from '@/hooks/useMetricsRegistry';
import type { MetricInfo } from '@/api/metrics';

interface PanelConfigModalProps {
  panel: Panel;
  isOpen: boolean;
  onClose: () => void;
  onSave: (updates: Partial<Panel>) => void;
}

type ConfigTab = 'queries' | 'options' | 'display';

export function PanelConfigModal({ panel, isOpen, onClose, onSave }: PanelConfigModalProps) {
  const { t } = useTranslation();
  const [activeTab, setActiveTab] = useState<ConfigTab>('queries');
  const [title, setTitle] = useState(panel.title);
  const [description, setDescription] = useState(panel.description || '');
  const [queries, setQueries] = useState<PanelQuery[]>(panel.queries || []);
  const [options, setOptions] = useState<PanelOptions>(panel.options);
  const [selectedQueryIndex, setSelectedQueryIndex] = useState(0);

  // Reset state when panel changes
  useEffect(() => {
    setTitle(panel.title);
    setDescription(panel.description || '');
    setQueries(panel.queries || []);
    setOptions(panel.options);
    setSelectedQueryIndex(0);
  }, [panel]);

  const handleSave = () => {
    onSave({
      title,
      description: description || undefined,
      queries: panel.type !== 'text' ? queries : undefined,
      options,
    });
    onClose();
  };

  const handleAddQuery = () => {
    const newQuery = createPanelQuery('', 'rate');
    setQueries([...queries, newQuery]);
    setSelectedQueryIndex(queries.length);
  };

  const handleUpdateQuery = (index: number, query: PanelQuery) => {
    const newQueries = [...queries];
    newQueries[index] = query;
    setQueries(newQueries);
  };

  const handleDeleteQuery = (index: number) => {
    const newQueries = queries.filter((_, i) => i !== index);
    setQueries(newQueries);
    if (selectedQueryIndex >= newQueries.length) {
      setSelectedQueryIndex(Math.max(0, newQueries.length - 1));
    }
  };

  const handleMetricSelect = (metric: MetricInfo) => {
    const defaultAgg = getDefaultAggregation(metric.metric_type);
    if (queries.length === 0) {
      // Create new query with selected metric
      const newQuery = createPanelQuery(metric.name, defaultAgg);
      setQueries([newQuery]);
      setSelectedQueryIndex(0);
    } else {
      // Update current query
      const newQueries = [...queries];
      newQueries[selectedQueryIndex] = {
        ...newQueries[selectedQueryIndex],
        metric: metric.name,
        aggregation: defaultAgg,
      };
      setQueries(newQueries);
    }
  };

  if (!isOpen) return null;

  const isTextPanel = panel.type === 'text';

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div className="bg-white dark:bg-gray-800 rounded-lg shadow-xl w-full max-w-5xl mx-4 h-[85vh] flex flex-col">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-4 border-b border-gray-200 dark:border-gray-700">
          <div className="flex items-center gap-3">
            <Settings className="w-5 h-5 text-gray-400" />
            <h3 className="text-lg font-semibold text-gray-900 dark:text-white">
              {t('dashboard.panelConfig.editPanel')}
            </h3>
          </div>
          <button
            onClick={onClose}
            className="p-1 text-gray-400 hover:text-gray-600 dark:hover:text-gray-300"
            title={t('common.close')}
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Tabs */}
        <div className="flex border-b border-gray-200 dark:border-gray-700">
          {!isTextPanel && (
            <button
              onClick={() => setActiveTab('queries')}
              className={`px-4 py-2 text-sm font-medium border-b-2 -mb-px ${
                activeTab === 'queries'
                  ? 'border-primary-600 text-primary-600'
                  : 'border-transparent text-gray-500 hover:text-gray-700 dark:hover:text-gray-300'
              }`}
            >
              <Database className="w-4 h-4 inline mr-2" />
              {t('dashboard.panelConfig.queries')}
            </button>
          )}
          <button
            onClick={() => setActiveTab('options')}
            className={`px-4 py-2 text-sm font-medium border-b-2 -mb-px ${
              activeTab === 'options'
                ? 'border-primary-600 text-primary-600'
                : 'border-transparent text-gray-500 hover:text-gray-700 dark:hover:text-gray-300'
            }`}
          >
            <Palette className="w-4 h-4 inline mr-2" />
            {isTextPanel ? t('dashboard.panelConfig.content') : t('dashboard.panelConfig.visualization')}
          </button>
          <button
            onClick={() => setActiveTab('display')}
            className={`px-4 py-2 text-sm font-medium border-b-2 -mb-px ${
              activeTab === 'display'
                ? 'border-primary-600 text-primary-600'
                : 'border-transparent text-gray-500 hover:text-gray-700 dark:hover:text-gray-300'
            }`}
          >
            <Settings className="w-4 h-4 inline mr-2" />
            {t('dashboard.panelConfig.display')}
          </button>
        </div>

        {/* Content */}
        <div className="flex-1 overflow-hidden">
          {activeTab === 'queries' && !isTextPanel && (
            <div className="flex h-full">
              {/* Metric Selector Sidebar */}
              <div className="w-64 border-r border-gray-200 dark:border-gray-700 flex-shrink-0">
                <MetricSelector
                  selectedMetric={queries[selectedQueryIndex]?.metric || null}
                  onSelect={handleMetricSelect}
                  className="h-full"
                />
              </div>

              {/* Query Builder */}
              <div className="flex-1 overflow-y-auto p-4">
                <div className="space-y-4">
                  {/* Query Tabs */}
                  <div className="flex items-center gap-2 flex-wrap">
                    {queries.map((query, index) => (
                      <button
                        key={query.id}
                        onClick={() => setSelectedQueryIndex(index)}
                        className={`px-3 py-1.5 text-sm rounded-lg flex items-center gap-2 ${
                          selectedQueryIndex === index
                            ? 'bg-primary-100 dark:bg-primary-900/30 text-primary-700 dark:text-primary-400'
                            : 'bg-gray-100 dark:bg-gray-700 text-gray-600 dark:text-gray-400 hover:bg-gray-200 dark:hover:bg-gray-600'
                        }`}
                      >
                        <div
                          className="w-2 h-2 rounded-full"
                          style={{ backgroundColor: query.color || '#6366f1' }}
                        />
                        {t('dashboard.panelConfig.queryLabel', { letter: String.fromCharCode(65 + index) })}
                      </button>
                    ))}
                    <button
                      onClick={handleAddQuery}
                      className="px-3 py-1.5 text-sm text-primary-600 hover:bg-primary-50 dark:hover:bg-primary-900/20 rounded-lg flex items-center gap-1"
                    >
                      <Plus className="w-4 h-4" />
                      {t('dashboard.panelConfig.addQuery')}
                    </button>
                  </div>

                  {/* Current Query Builder */}
                  {queries[selectedQueryIndex] && (
                    <QueryBuilder
                      query={queries[selectedQueryIndex]}
                      onChange={(q) => handleUpdateQuery(selectedQueryIndex, q)}
                      onDelete={queries.length > 1 ? () => handleDeleteQuery(selectedQueryIndex) : undefined}
                      showDelete={queries.length > 1}
                    />
                  )}

                  {queries.length === 0 && (
                    <div className="text-center py-8 text-gray-500 dark:text-gray-400">
                      <p>{t('dashboard.panelConfig.selectMetricPrompt')}</p>
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {activeTab === 'options' && (
            <div className="p-6 overflow-y-auto h-full">
              <VisualizationOptions
                type={panel.type}
                options={options}
                onChange={setOptions}
              />
            </div>
          )}

          {activeTab === 'display' && (
            <div className="p-6 overflow-y-auto h-full">
              <div className="max-w-lg space-y-4">
                <div>
                  <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                    {t('dashboard.panelConfig.title')}
                  </label>
                  <input
                    type="text"
                    value={title}
                    onChange={(e) => setTitle(e.target.value)}
                    className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                  />
                </div>
                <div>
                  <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
                    {t('dashboard.panelConfig.descriptionOptional')}
                  </label>
                  <textarea
                    value={description}
                    onChange={(e) => setDescription(e.target.value)}
                    rows={3}
                    className="w-full px-3 py-2 border border-gray-300 rounded-lg focus:ring-2 focus:ring-primary-500 focus:border-primary-500 dark:bg-gray-700 dark:border-gray-600 dark:text-white"
                  />
                </div>
              </div>
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="flex justify-end gap-2 px-6 py-4 border-t border-gray-200 dark:border-gray-700 bg-gray-50 dark:bg-gray-900/50">
          <button
            onClick={onClose}
            className="px-4 py-2 text-sm font-medium text-gray-700 bg-white border border-gray-300 rounded-lg hover:bg-gray-50 dark:bg-gray-700 dark:text-gray-300 dark:border-gray-600 dark:hover:bg-gray-600"
          >
            {t('common.cancel')}
          </button>
          <button
            onClick={handleSave}
            className="px-4 py-2 text-sm font-medium text-white bg-primary-600 rounded-lg hover:bg-primary-700"
          >
            {t('common.apply')}
          </button>
        </div>
      </div>
    </div>
  );
}

// ==================== Visualization Options ====================

interface VisualizationOptionsProps {
  type: Panel['type'];
  options: PanelOptions;
  onChange: (options: PanelOptions) => void;
}

function VisualizationOptions({ type, options, onChange }: VisualizationOptionsProps) {
  const { t } = useTranslation();
  switch (type) {
    case 'timeseries':
      return (
        <TimeSeriesOptionsEditor
          options={options.type === 'timeseries' ? options.options : createDefaultTimeSeriesOptions()}
          onChange={(opts) => onChange({ type: 'timeseries', options: opts })}
        />
      );
    case 'pie':
      return (
        <PieOptionsEditor
          options={options.type === 'pie' ? options.options : createDefaultPieOptions()}
          onChange={(opts) => onChange({ type: 'pie', options: opts })}
        />
      );
    case 'gauge':
      return (
        <GaugeOptionsEditor
          options={options.type === 'gauge' ? options.options : createDefaultGaugeOptions()}
          onChange={(opts) => onChange({ type: 'gauge', options: opts })}
        />
      );
    case 'stat':
      return (
        <StatOptionsEditor
          options={options.type === 'stat' ? options.options : createDefaultStatOptions()}
          onChange={(opts) => onChange({ type: 'stat', options: opts })}
        />
      );
    case 'text':
      return (
        <TextOptionsEditor
          options={options.type === 'text' ? options.options : createDefaultTextOptions()}
          onChange={(opts) => onChange({ type: 'text', options: opts })}
        />
      );
    default:
      return <div>{t('dashboard.panelConfig.unknownPanelType')}</div>;
  }
}

// ==================== Options Editors ====================

function TimeSeriesOptionsEditor({
  options,
  onChange,
}: {
  options: TimeSeriesOptions;
  onChange: (options: TimeSeriesOptions) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="space-y-4 max-w-lg">
      <h4 className="font-medium text-gray-900 dark:text-white">{t('dashboard.panelConfig.timeSeriesOptions')}</h4>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.chartStyle')}
        </label>
        <select
          value={options.style}
          onChange={(e) => onChange({ ...options, style: e.target.value as 'line' | 'area' | 'bars' })}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        >
          <option value="line">{t('dashboard.panelConfig.styleLine')}</option>
          <option value="area">{t('dashboard.panelConfig.styleArea')}</option>
          <option value="bars">{t('dashboard.panelConfig.styleBars')}</option>
        </select>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          id="showLegend"
          checked={options.showLegend}
          onChange={(e) => onChange({ ...options, showLegend: e.target.checked })}
          className="rounded border-gray-300 text-primary-600 focus:ring-primary-500"
        />
        <label htmlFor="showLegend" className="text-sm text-gray-700 dark:text-gray-300">
          {t('dashboard.panelConfig.showLegend')}
        </label>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          id="stacked"
          checked={options.stacked}
          onChange={(e) => onChange({ ...options, stacked: e.target.checked })}
          className="rounded border-gray-300 text-primary-600 focus:ring-primary-500"
        />
        <label htmlFor="stacked" className="text-sm text-gray-700 dark:text-gray-300">
          {t('dashboard.panelConfig.stacked')}
        </label>
      </div>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.lineWidth')}
        </label>
        <input
          type="range"
          min="1"
          max="5"
          value={options.lineWidth}
          onChange={(e) => onChange({ ...options, lineWidth: parseInt(e.target.value) })}
          className="w-full"
        />
        <span className="text-sm text-gray-500">{options.lineWidth}px</span>
      </div>
    </div>
  );
}

function PieOptionsEditor({
  options,
  onChange,
}: {
  options: PieOptions;
  onChange: (options: PieOptions) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="space-y-4 max-w-lg">
      <h4 className="font-medium text-gray-900 dark:text-white">{t('dashboard.panelConfig.pieChartOptions')}</h4>

      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          id="donut"
          checked={options.donut}
          onChange={(e) => onChange({ ...options, donut: e.target.checked })}
          className="rounded border-gray-300 text-primary-600 focus:ring-primary-500"
        />
        <label htmlFor="donut" className="text-sm text-gray-700 dark:text-gray-300">
          {t('dashboard.panelConfig.donutStyle')}
        </label>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          id="showLabels"
          checked={options.showLabels}
          onChange={(e) => onChange({ ...options, showLabels: e.target.checked })}
          className="rounded border-gray-300 text-primary-600 focus:ring-primary-500"
        />
        <label htmlFor="showLabels" className="text-sm text-gray-700 dark:text-gray-300">
          {t('dashboard.panelConfig.showLabels')}
        </label>
      </div>

      <div className="flex items-center gap-2">
        <input
          type="checkbox"
          id="showLegend"
          checked={options.showLegend}
          onChange={(e) => onChange({ ...options, showLegend: e.target.checked })}
          className="rounded border-gray-300 text-primary-600 focus:ring-primary-500"
        />
        <label htmlFor="showLegend" className="text-sm text-gray-700 dark:text-gray-300">
          {t('dashboard.panelConfig.showLegend')}
        </label>
      </div>
    </div>
  );
}

function GaugeOptionsEditor({
  options,
  onChange,
}: {
  options: GaugeOptions;
  onChange: (options: GaugeOptions) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="space-y-4 max-w-lg">
      <h4 className="font-medium text-gray-900 dark:text-white">{t('dashboard.panelConfig.gaugeOptions')}</h4>

      <div className="grid grid-cols-2 gap-4">
        <div>
          <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
            {t('dashboard.panelConfig.minValue')}
          </label>
          <input
            type="number"
            value={options.min}
            onChange={(e) => onChange({ ...options, min: parseFloat(e.target.value) })}
            className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          />
        </div>
        <div>
          <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
            {t('dashboard.panelConfig.maxValue')}
          </label>
          <input
            type="number"
            value={options.max}
            onChange={(e) => onChange({ ...options, max: parseFloat(e.target.value) })}
            className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          />
        </div>
      </div>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.unit')}
        </label>
        <input
          type="text"
          value={options.unit || ''}
          onChange={(e) => onChange({ ...options, unit: e.target.value })}
          placeholder={t('dashboard.panelConfig.unitPlaceholder')}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        />
      </div>
    </div>
  );
}

function StatOptionsEditor({
  options,
  onChange,
}: {
  options: StatOptions;
  onChange: (options: StatOptions) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="space-y-4 max-w-lg">
      <h4 className="font-medium text-gray-900 dark:text-white">{t('dashboard.panelConfig.statOptions')}</h4>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.colorMode')}
        </label>
        <select
          value={options.colorMode}
          onChange={(e) => onChange({ ...options, colorMode: e.target.value as StatOptions['colorMode'] })}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        >
          <option value="value">{t('dashboard.panelConfig.colorValue')}</option>
          <option value="background">{t('dashboard.panelConfig.colorBackground')}</option>
          <option value="none">{t('dashboard.panelConfig.colorNone')}</option>
        </select>
      </div>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.graphMode')}
        </label>
        <select
          value={options.graphMode}
          onChange={(e) => onChange({ ...options, graphMode: e.target.value as StatOptions['graphMode'] })}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        >
          <option value="none">{t('dashboard.panelConfig.colorNone')}</option>
          <option value="area">{t('dashboard.panelConfig.styleArea')}</option>
        </select>
      </div>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.decimals')}
        </label>
        <input
          type="number"
          min="0"
          max="10"
          value={options.decimals ?? 2}
          onChange={(e) => onChange({ ...options, decimals: parseInt(e.target.value) })}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        />
      </div>
    </div>
  );
}

function TextOptionsEditor({
  options,
  onChange,
}: {
  options: TextOptions;
  onChange: (options: TextOptions) => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="space-y-4">
      <h4 className="font-medium text-gray-900 dark:text-white">{t('dashboard.panelConfig.textContent')}</h4>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.mode')}
        </label>
        <select
          value={options.mode}
          onChange={(e) => onChange({ ...options, mode: e.target.value as TextOptions['mode'] })}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg dark:bg-gray-700 dark:border-gray-600 dark:text-white"
        >
          <option value="markdown">{t('dashboard.panelConfig.markdown')}</option>
          <option value="html">{t('dashboard.panelConfig.html')}</option>
        </select>
      </div>

      <div>
        <label className="block text-sm font-medium text-gray-700 dark:text-gray-300 mb-1">
          {t('dashboard.panelConfig.content')}
        </label>
        <textarea
          value={options.content}
          onChange={(e) => onChange({ ...options, content: e.target.value })}
          rows={12}
          className="w-full px-3 py-2 border border-gray-300 rounded-lg font-mono text-sm dark:bg-gray-700 dark:border-gray-600 dark:text-white"
          placeholder={t('dashboard.panelConfig.textPlaceholder')}
        />
      </div>
    </div>
  );
}
