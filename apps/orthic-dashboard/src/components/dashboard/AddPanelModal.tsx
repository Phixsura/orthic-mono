/**
 * AddPanelModal - Modal for adding new panels to a dashboard
 */

import React, { useState } from 'react';
import { useTranslation } from 'react-i18next';
import {
  X,
  LineChart,
  PieChart,
  Gauge,
  Hash,
  FileText,
  LayoutGrid,
} from 'lucide-react';
import type { PanelType } from '@/types/dashboard';

interface AddPanelModalProps {
  isOpen: boolean;
  onClose: () => void;
  onAdd: (type: PanelType, title: string) => void;
}

interface PanelTypeOption {
  type: PanelType;
  nameKey: string;
  descriptionKey: string;
  icon: React.ReactNode;
}

const PANEL_TYPES: PanelTypeOption[] = [
  {
    type: 'timeseries',
    nameKey: 'dashboard.addPanel.timeSeries',
    descriptionKey: 'dashboard.addPanel.timeSeriesDesc',
    icon: <LineChart className="w-8 h-8" />,
  },
  {
    type: 'pie',
    nameKey: 'dashboard.addPanel.pieChart',
    descriptionKey: 'dashboard.addPanel.pieChartDesc',
    icon: <PieChart className="w-8 h-8" />,
  },
  {
    type: 'gauge',
    nameKey: 'dashboard.addPanel.gauge',
    descriptionKey: 'dashboard.addPanel.gaugeDesc',
    icon: <Gauge className="w-8 h-8" />,
  },
  {
    type: 'stat',
    nameKey: 'dashboard.addPanel.stat',
    descriptionKey: 'dashboard.addPanel.statDesc',
    icon: <Hash className="w-8 h-8" />,
  },
  {
    type: 'text',
    nameKey: 'dashboard.addPanel.text',
    descriptionKey: 'dashboard.addPanel.textDesc',
    icon: <FileText className="w-8 h-8" />,
  },
];

export function AddPanelModal({ isOpen, onClose, onAdd }: AddPanelModalProps) {
  const { t } = useTranslation();
  const [selectedType, setSelectedType] = useState<PanelType | null>(null);
  const [panelTitle, setPanelTitle] = useState('');
  const [step, setStep] = useState<'type' | 'title'>('type');

  const handleSelectType = (type: PanelType) => {
    setSelectedType(type);
    setStep('title');
    // Set default title based on type
    const typeInfo = PANEL_TYPES.find((pt) => pt.type === type);
    setPanelTitle(t('dashboard.addPanel.newPanel', { type: typeInfo ? t(typeInfo.nameKey) : t('dashboard.addPanel.panel') }));
  };

  const handleCreate = () => {
    if (selectedType && panelTitle.trim()) {
      onAdd(selectedType, panelTitle.trim());
      handleClose();
    }
  };

  const handleClose = () => {
    setSelectedType(null);
    setPanelTitle('');
    setStep('type');
    onClose();
  };

  const handleBack = () => {
    setStep('type');
    setSelectedType(null);
    setPanelTitle('');
  };

  if (!isOpen) return null;

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 backdrop-blur-sm animate-in fade-in duration-200">
      <div className="bg-white rounded-2xl shadow-2xl w-full max-w-lg mx-4 animate-in zoom-in duration-200">
        {/* Header */}
        <div className="flex items-center justify-between px-6 py-5 border-b border-slate-100">
          <div className="flex items-center gap-3">
            <div className="w-10 h-10 flex items-center justify-center bg-indigo-50 rounded-xl">
              <LayoutGrid className="w-5 h-5 text-indigo-600" />
            </div>
            <div>
              <h3 className="text-lg font-semibold text-slate-900">
                {step === 'type' ? t('dashboard.addPanel.addPanel') : t('dashboard.addPanel.panelTitle')}
              </h3>
              <p className="text-xs text-slate-500">
                {step === 'type' ? t('dashboard.addPanel.chooseType') : t('dashboard.addPanel.giveName')}
              </p>
            </div>
          </div>
          <button
            onClick={handleClose}
            className="p-2 text-slate-400 hover:text-slate-600 hover:bg-slate-100 rounded-lg transition-colors"
            title={t('common.close')}
          >
            <X className="w-5 h-5" />
          </button>
        </div>

        {/* Content */}
        <div className="p-6">
          {step === 'type' ? (
            <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
              {PANEL_TYPES.map((option) => (
                <button
                  key={option.type}
                  onClick={() => handleSelectType(option.type)}
                  className="flex flex-col items-center p-5 bg-slate-50 border-2 border-transparent rounded-xl hover:border-indigo-500 hover:bg-indigo-50 transition-all duration-200 group cursor-pointer"
                >
                  <div className="text-slate-400 group-hover:text-indigo-600 transition-colors mb-3">
                    {option.icon}
                  </div>
                  <span className="text-sm font-semibold text-slate-700 group-hover:text-indigo-700">
                    {t(option.nameKey)}
                  </span>
                  <span className="text-xs text-slate-500 text-center mt-1.5 leading-relaxed">
                    {t(option.descriptionKey)}
                  </span>
                </button>
              ))}
            </div>
          ) : (
            <>
              <p className="text-sm text-slate-600 mb-4">
                {t('dashboard.addPanel.enterTitle')} <span className="font-medium text-indigo-600">{PANEL_TYPES.find((pt) => pt.type === selectedType) ? t(PANEL_TYPES.find((pt) => pt.type === selectedType)!.nameKey) : ''}</span>
              </p>
              <input
                type="text"
                value={panelTitle}
                onChange={(e) => setPanelTitle(e.target.value)}
                placeholder={t('dashboard.addPanel.panelTitlePlaceholder')}
                className="w-full px-4 py-3 border border-slate-200 rounded-xl focus:ring-2 focus:ring-indigo-500/20 focus:border-indigo-500 text-slate-900 placeholder-slate-400 transition-all"
                autoFocus
                onKeyDown={(e) => e.key === 'Enter' && handleCreate()}
              />
            </>
          )}
        </div>

        {/* Footer */}
        <div className="flex justify-between items-center px-6 py-4 border-t border-slate-100 bg-slate-50/50 rounded-b-2xl">
          {step === 'title' ? (
            <>
              <button
                onClick={handleBack}
                className="px-4 py-2.5 text-sm font-medium text-slate-700 bg-white border border-slate-200 rounded-xl hover:bg-slate-50 hover:border-slate-300 transition-all"
              >
                {t('common.back')}
              </button>
              <button
                onClick={handleCreate}
                disabled={!panelTitle.trim()}
                className="px-5 py-2.5 text-sm font-medium text-white bg-indigo-600 rounded-xl hover:bg-indigo-700 shadow-sm hover:shadow disabled:opacity-50 disabled:cursor-not-allowed transition-all"
              >
                {t('dashboard.addPanel.addPanel')}
              </button>
            </>
          ) : (
            <div className="ml-auto">
              <button
                onClick={handleClose}
                className="px-4 py-2.5 text-sm font-medium text-slate-700 bg-white border border-slate-200 rounded-xl hover:bg-slate-50 hover:border-slate-300 transition-all"
              >
                {t('common.cancel')}
              </button>
            </div>
          )}
        </div>
      </div>
    </div>
  );
}
