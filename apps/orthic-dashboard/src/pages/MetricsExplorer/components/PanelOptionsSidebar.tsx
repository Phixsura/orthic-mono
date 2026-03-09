/**
 * Panel Options Sidebar Component
 *
 * Right sidebar for configuring panel options: legend, tooltip, axis, graph styles.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronDown, Eye, EyeOff } from 'lucide-react';
import type { PanelConfig } from '@/types/metricsExplorer';

interface PanelOptionsSidebarProps {
  config: PanelConfig;
  onConfigChange: (config: Partial<PanelConfig>) => void;
}

export function PanelOptionsSidebar({ config, onConfigChange }: PanelOptionsSidebarProps) {
  const { t } = useTranslation();
  const [expandedSections, setExpandedSections] = useState<Record<string, boolean>>({
    panel: true,
    legend: true,
    axis: false,
    tooltip: false,
    graph: false,
  });

  const toggleSection = (section: string) => {
    setExpandedSections((prev) => ({ ...prev, [section]: !prev[section] }));
  };

  return (
    <div className="w-72 bg-white border-l border-slate-200 overflow-y-auto shadow-sm">
      {/* Search */}
      <div className="p-3 border-b border-slate-200">
        <input
          type="text"
          placeholder={t('metrics.searchOptions', 'Search options...')}
          className="w-full px-3 py-1.5 text-sm bg-slate-50 border border-slate-300 rounded text-slate-700 placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
        />
      </div>

      {/* Panel Options Section */}
      <div className="border-b border-slate-200">
        <button
          onClick={() => toggleSection('panel')}
          className="w-full flex items-center justify-between px-4 py-3 text-sm font-medium text-slate-700 hover:bg-slate-50"
        >
          <span>{t('metrics.panelOptions', 'Panel options')}</span>
          <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${expandedSections.panel ? '' : '-rotate-90'}`} />
        </button>
        {expandedSections.panel && (
          <div className="px-4 pb-4 space-y-4">
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.title', 'Title')}</label>
              <input
                type="text"
                value={config.title}
                onChange={(e) => onConfigChange({ title: e.target.value })}
                placeholder={t('metrics.panelTitlePlaceholder', 'Panel Title')}
                className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              />
            </div>
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.description', 'Description')}</label>
              <textarea
                value={config.description}
                onChange={(e) => onConfigChange({ description: e.target.value })}
                placeholder={t('metrics.panelDescriptionPlaceholder', 'Panel description...')}
                rows={2}
                className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500 resize-none"
              />
            </div>
          </div>
        )}
      </div>

      {/* Legend Section */}
      <div className="border-b border-slate-200">
        <button
          onClick={() => toggleSection('legend')}
          className="w-full flex items-center justify-between px-4 py-3 text-sm font-medium text-slate-700 hover:bg-slate-50"
        >
          <span>{t('metrics.legend', 'Legend')}</span>
          <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${expandedSections.legend ? '' : '-rotate-90'}`} />
        </button>
        {expandedSections.legend && (
          <div className="px-4 pb-4 space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-500">{t('metrics.visibility', 'Visibility')}</span>
              <button
                onClick={() => onConfigChange({ legendVisible: !config.legendVisible })}
                className={`p-1.5 rounded ${config.legendVisible ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-500'}`}
              >
                {config.legendVisible ? <Eye className="w-4 h-4" /> : <EyeOff className="w-4 h-4" />}
              </button>
            </div>
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.mode', 'Mode')}</label>
              <div className="flex gap-1">
                <button
                  onClick={() => onConfigChange({ legendMode: 'list' })}
                  className={`flex-1 px-3 py-1.5 text-xs rounded ${config.legendMode === 'list' ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                >
                  {t('metrics.list', 'List')}
                </button>
                <button
                  onClick={() => onConfigChange({ legendMode: 'table' })}
                  className={`flex-1 px-3 py-1.5 text-xs rounded ${config.legendMode === 'table' ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                >
                  {t('metrics.table', 'Table')}
                </button>
              </div>
            </div>
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.placement', 'Placement')}</label>
              <div className="flex gap-1">
                <button
                  onClick={() => onConfigChange({ legendPosition: 'bottom' })}
                  className={`flex-1 px-3 py-1.5 text-xs rounded ${config.legendPosition === 'bottom' ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                >
                  {t('metrics.bottom', 'Bottom')}
                </button>
                <button
                  onClick={() => onConfigChange({ legendPosition: 'right' })}
                  className={`flex-1 px-3 py-1.5 text-xs rounded ${config.legendPosition === 'right' ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                >
                  {t('metrics.right', 'Right')}
                </button>
              </div>
            </div>
            {/* Legend Values - Only show when mode is 'table' */}
            {config.legendMode === 'table' && (
              <div>
                <label className="block text-xs text-slate-500 mb-2">{t('metrics.values', 'Values')}</label>
                <div className="grid grid-cols-2 gap-2">
                  {(['min', 'max', 'avg', 'current', 'total'] as const).map((key) => (
                    <label key={key} className="flex items-center gap-2 text-xs text-slate-600 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={config.legendValues[key]}
                        onChange={(e) =>
                          onConfigChange({
                            legendValues: { ...config.legendValues, [key]: e.target.checked },
                          })
                        }
                        className="w-3.5 h-3.5 rounded border-slate-300 bg-white text-primary-500 focus:ring-primary-500 focus:ring-offset-0"
                      />
                      <span className="capitalize">{key}</span>
                    </label>
                  ))}
                </div>
              </div>
            )}
          </div>
        )}
      </div>

      {/* Tooltip Section */}
      <div className="border-b border-slate-200">
        <button
          onClick={() => toggleSection('tooltip')}
          className="w-full flex items-center justify-between px-4 py-3 text-sm font-medium text-slate-700 hover:bg-slate-50"
        >
          <span>{t('metrics.tooltip', 'Tooltip')}</span>
          <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${expandedSections.tooltip ? '' : '-rotate-90'}`} />
        </button>
        {expandedSections.tooltip && (
          <div className="px-4 pb-4">
            <label className="block text-xs text-slate-500 mb-1">{t('metrics.tooltipMode', 'Tooltip mode')}</label>
            <div className="flex gap-1">
              {(['single', 'all', 'hidden'] as const).map((mode) => (
                <button
                  key={mode}
                  onClick={() => onConfigChange({ tooltipMode: mode })}
                  className={`flex-1 px-2 py-1.5 text-xs rounded capitalize ${config.tooltipMode === mode ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                >
                  {mode}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Axis Section - Grafana style */}
      <div className="border-b border-slate-200">
        <button
          onClick={() => toggleSection('axis')}
          className="w-full flex items-center justify-between px-4 py-3 text-sm font-medium text-slate-700 hover:bg-slate-50"
        >
          <span>{t('metrics.axis', 'Axis')}</span>
          <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${expandedSections.axis ? '' : '-rotate-90'}`} />
        </button>
        {expandedSections.axis && (
          <div className="px-4 pb-4 space-y-3">
            {/* Show/Hide Axes */}
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-500">{t('metrics.showXAxis', 'Show X axis')}</span>
              <button
                onClick={() => onConfigChange({ axis: { ...config.axis, showX: !config.axis.showX } })}
                className={`w-10 h-5 rounded-full transition-colors ${config.axis.showX ? 'bg-primary-500' : 'bg-slate-300'}`}
              >
                <div
                  className={`w-4 h-4 bg-white rounded-full shadow transition-transform ${config.axis.showX ? 'translate-x-5' : 'translate-x-0.5'}`}
                />
              </button>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-500">{t('metrics.showYAxis', 'Show Y axis')}</span>
              <button
                onClick={() => onConfigChange({ axis: { ...config.axis, showY: !config.axis.showY } })}
                className={`w-10 h-5 rounded-full transition-colors ${config.axis.showY ? 'bg-primary-500' : 'bg-slate-300'}`}
              >
                <div
                  className={`w-4 h-4 bg-white rounded-full shadow transition-transform ${config.axis.showY ? 'translate-x-5' : 'translate-x-0.5'}`}
                />
              </button>
            </div>
            {/* Y-Axis Label */}
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.yAxisLabel', 'Y-axis label')}</label>
              <input
                type="text"
                value={config.axis.yAxisLabel}
                onChange={(e) => onConfigChange({ axis: { ...config.axis, yAxisLabel: e.target.value } })}
                placeholder={t('metrics.labelPlaceholder', 'Label...')}
                className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              />
            </div>
            {/* Y-Axis Unit - Grafana-style categories */}
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.unit', 'Unit')}</label>
              <select
                value={config.axis.yAxisUnit}
                onChange={(e) =>
                  onConfigChange({ axis: { ...config.axis, yAxisUnit: e.target.value as PanelConfig['axis']['yAxisUnit'] } })
                }
                className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              >
                <optgroup label={t('metrics.units.misc')}>
                  <option value="none">{t('metrics.units.none')}</option>
                  <option value="short">{t('metrics.units.short')}</option>
                  <option value="percent">{t('metrics.units.percent')}</option>
                  <option value="percentunit">{t('metrics.units.percentUnit')}</option>
                </optgroup>
                <optgroup label={t('metrics.units.data')}>
                  <option value="bytes">{t('metrics.units.bytesIec')}</option>
                  <option value="decbytes">{t('metrics.units.bytesSi')}</option>
                  <option value="bits">{t('metrics.units.bitsIec')}</option>
                  <option value="decbits">{t('metrics.units.bitsSi')}</option>
                </optgroup>
                <optgroup label={t('metrics.units.dataRate')}>
                  <option value="bytesRate">{t('metrics.units.bytesSecIec')}</option>
                  <option value="Bps">{t('metrics.units.bytesSecSi')}</option>
                  <option value="bps">{t('metrics.units.bitsSec')}</option>
                </optgroup>
                <optgroup label={t('metrics.units.throughput')}>
                  <option value="reqps">{t('metrics.units.requestsSec')}</option>
                  <option value="ops">{t('metrics.units.opsSec')}</option>
                  <option value="rps">{t('metrics.units.readsSec')}</option>
                  <option value="wps">{t('metrics.units.writesSec')}</option>
                  <option value="iops">{t('metrics.units.ioOpsSec')}</option>
                </optgroup>
                <optgroup label={t('metrics.units.time')}>
                  <option value="duration">{t('metrics.units.durationMs')}</option>
                  <option value="durationS">{t('metrics.units.durationS')}</option>
                  <option value="hertz">{t('metrics.units.hertz')}</option>
                </optgroup>
                <optgroup label={t('metrics.units.currency')}>
                  <option value="currencyUSD">{t('metrics.units.dollars')}</option>
                  <option value="currencyEUR">{t('metrics.units.euro')}</option>
                  <option value="currencyCNY">{t('metrics.units.yuan')}</option>
                </optgroup>
              </select>
            </div>
            {/* Y-Axis Min/Max */}
            <div className="grid grid-cols-2 gap-2">
              <div>
                <label className="block text-xs text-slate-500 mb-1">{t('metrics.min', 'Min')}</label>
                <input
                  type="text"
                  value={config.axis.yAxisMin}
                  onChange={(e) => onConfigChange({ axis: { ...config.axis, yAxisMin: e.target.value } })}
                  placeholder={t('common.auto', 'Auto')}
                  className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
                />
              </div>
              <div>
                <label className="block text-xs text-slate-500 mb-1">{t('metrics.max', 'Max')}</label>
                <input
                  type="text"
                  value={config.axis.yAxisMax}
                  onChange={(e) => onConfigChange({ axis: { ...config.axis, yAxisMax: e.target.value } })}
                  placeholder={t('common.auto', 'Auto')}
                  className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
                />
              </div>
            </div>
            {/* Y-Axis Decimals */}
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.decimals', 'Decimals')}</label>
              <select
                value={config.axis.yAxisDecimals}
                onChange={(e) =>
                  onConfigChange({
                    axis: { ...config.axis, yAxisDecimals: e.target.value as PanelConfig['axis']['yAxisDecimals'] },
                  })
                }
                className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
              >
                <option value="auto">Auto</option>
                <option value="0">0</option>
                <option value="1">1</option>
                <option value="2">2</option>
                <option value="3">3</option>
              </select>
            </div>
            {/* Y-Axis Scale */}
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.scale', 'Scale')}</label>
              <div className="flex gap-1">
                {(['linear', 'log2', 'log10'] as const).map((scale) => (
                  <button
                    key={scale}
                    onClick={() => onConfigChange({ axis: { ...config.axis, yAxisScale: scale } })}
                    className={`flex-1 px-2 py-1.5 text-xs rounded ${config.axis.yAxisScale === scale ? 'bg-primary-500 text-white' : 'bg-slate-100 text-slate-600 hover:bg-slate-200'}`}
                  >
                    {scale === 'linear' ? t('metrics.scaleLinear') : scale === 'log2' ? t('metrics.scaleLog2') : t('metrics.scaleLog10')}
                  </button>
                ))}
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Graph Styles Section */}
      <div className="border-b border-slate-200">
        <button
          onClick={() => toggleSection('graph')}
          className="w-full flex items-center justify-between px-4 py-3 text-sm font-medium text-slate-700 hover:bg-slate-50"
        >
          <span>{t('metrics.graphStyles', 'Graph styles')}</span>
          <ChevronDown className={`w-4 h-4 text-slate-400 transition-transform ${expandedSections.graph ? '' : '-rotate-90'}`} />
        </button>
        {expandedSections.graph && (
          <div className="px-4 pb-4 space-y-3">
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.lineWidth', 'Line width')}</label>
              <input
                type="range"
                min="1"
                max="5"
                value={config.lineWidth}
                onChange={(e) => onConfigChange({ lineWidth: Number(e.target.value) })}
                className="w-full accent-primary-500"
              />
              <div className="text-xs text-slate-400 text-right">{config.lineWidth}px</div>
            </div>
            <div>
              <label className="block text-xs text-slate-500 mb-1">{t('metrics.fillOpacity', 'Fill opacity')}</label>
              <input
                type="range"
                min="0"
                max="100"
                value={config.fillOpacity}
                onChange={(e) => onConfigChange({ fillOpacity: Number(e.target.value) })}
                className="w-full accent-primary-500"
              />
              <div className="text-xs text-slate-400 text-right">{config.fillOpacity}%</div>
            </div>
            <div className="flex items-center justify-between">
              <span className="text-xs text-slate-500">{t('metrics.gradientFill', 'Gradient fill')}</span>
              <button
                onClick={() => onConfigChange({ gradientFill: !config.gradientFill })}
                className={`w-10 h-5 rounded-full transition-colors ${config.gradientFill ? 'bg-primary-500' : 'bg-slate-300'}`}
              >
                <div
                  className={`w-4 h-4 bg-white rounded-full shadow transition-transform ${config.gradientFill ? 'translate-x-5' : 'translate-x-0.5'}`}
                />
              </button>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
