/**
 * Applied Operation Card Component
 *
 * Displays an applied operation with its parameters.
 */

import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { ChevronRight, X } from 'lucide-react';
import type { AppliedOperation, OperationParam } from '@/types/metricsExplorer';

interface AppliedOperationCardProps {
  applied: AppliedOperation;
  availableLabels: string[];
  onUpdateParams: (params: Record<string, string | number | string[]>) => void;
  onRemove: () => void;
}

export function AppliedOperationCard({
  applied,
  availableLabels,
  onUpdateParams,
  onRemove,
}: AppliedOperationCardProps) {
  const { t } = useTranslation();
  const [expanded, setExpanded] = useState(true);

  const renderParamInput = (param: OperationParam) => {
    const value = applied.params[param.name] ?? param.default ?? '';

    if (param.type === 'label') {
      // Multi-select for labels (for "by" parameter)
      const selectedLabels = Array.isArray(value) ? value : [];
      return (
        <div className="flex items-center gap-1 flex-wrap">
          {selectedLabels.map((label) => (
            <span
              key={label}
              className="inline-flex items-center gap-1 px-2 py-0.5 bg-primary-100 text-primary-700 rounded text-xs"
            >
              {label}
              <button
                onClick={() =>
                  onUpdateParams({
                    ...applied.params,
                    [param.name]: selectedLabels.filter((l) => l !== label),
                  })
                }
                className="hover:bg-primary-200 rounded"
              >
                <X className="w-3 h-3" />
              </button>
            </span>
          ))}
          <select
            className="appearance-none bg-slate-50 border border-dashed border-slate-300 text-slate-600 text-xs rounded px-2 py-0.5 focus:border-primary-500 focus:ring-1 focus:ring-primary-500 outline-none"
            value=""
            onChange={(e) => {
              if (e.target.value && !selectedLabels.includes(e.target.value)) {
                onUpdateParams({
                  ...applied.params,
                  [param.name]: [...selectedLabels, e.target.value],
                });
              }
            }}
          >
            <option value="">+ label</option>
            {availableLabels
              .filter((l) => !selectedLabels.includes(l))
              .map((l) => (
                <option key={l} value={l}>
                  {l}
                </option>
              ))}
          </select>
        </div>
      );
    }

    if (param.type === 'number') {
      return (
        <input
          type="number"
          value={value as number}
          onChange={(e) =>
            onUpdateParams({ ...applied.params, [param.name]: parseFloat(e.target.value) || 0 })
          }
          className="w-20 px-2 py-0.5 text-xs bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
        />
      );
    }

    return (
      <input
        type="text"
        value={value as string}
        onChange={(e) => onUpdateParams({ ...applied.params, [param.name]: e.target.value })}
        placeholder={param.name}
        className="flex-1 px-2 py-0.5 text-xs bg-white border border-slate-300 rounded text-slate-700 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500 font-mono"
      />
    );
  };

  return (
    <div className="bg-slate-50 rounded border border-slate-200">
      {/* Header */}
      <div className="flex items-center justify-between px-3 py-2">
        <button
          onClick={() => setExpanded(!expanded)}
          className="flex items-center gap-2 text-sm text-slate-700 hover:text-slate-900"
        >
          <ChevronRight className={`w-4 h-4 text-slate-400 transition-transform ${expanded ? 'rotate-90' : ''}`} />
          <span className="font-medium">{applied.operation.name}</span>
        </button>
        <button
          onClick={onRemove}
          className="p-1 text-slate-400 hover:text-error-500 hover:bg-slate-100 rounded"
          title={t('common.delete')}
        >
          <X className="w-4 h-4" />
        </button>
      </div>

      {/* Params */}
      {expanded && applied.operation.params && applied.operation.params.length > 0 && (
        <div className="px-3 pb-3 space-y-2 border-t border-slate-200 pt-2">
          {applied.operation.params.map((param) => (
            <div key={param.name} className="flex items-center gap-2">
              <span className="text-xs text-slate-500 w-16">{param.name}</span>
              {renderParamInput(param)}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
