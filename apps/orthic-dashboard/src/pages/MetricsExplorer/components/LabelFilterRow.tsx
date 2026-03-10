/**
 * Label Filter Row Component
 *
 * A single filter row with label, operator, and value selectors.
 */

import { useState, useMemo, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { ChevronDown, X } from 'lucide-react';
import { metricsApi } from '@/api/metrics';
import type { FilterRow, FilterOperator } from '@/types/metricsExplorer';

interface LabelFilterRowProps {
  filter: FilterRow;
  availableLabels: string[];
  onUpdate: (filter: FilterRow) => void;
  onRemove: () => void;
  dateRange: { start: string; end: string };
}

export function LabelFilterRow({
  filter,
  availableLabels,
  onUpdate,
  onRemove,
  dateRange,
}: LabelFilterRowProps) {
  const { t } = useTranslation();
  const [showLabelDropdown, setShowLabelDropdown] = useState(false);
  const [showValueDropdown, setShowValueDropdown] = useState(false);
  const [labelSearch, setLabelSearch] = useState('');
  const [valueSearch, setValueSearch] = useState(filter.value);
  const labelRef = useRef<HTMLDivElement>(null);
  const valueRef = useRef<HTMLDivElement>(null);

  // Operator options with descriptions
  const operatorOptions: { value: FilterOperator; label: string; desc: string }[] = [
    { value: '=', label: '=', desc: t('metrics.operators.eq', 'Equals') },
    { value: '!=', label: '!=', desc: t('metrics.operators.neq', 'Not equals') },
    { value: '=~', label: '=~', desc: t('metrics.operators.regex', 'Regex match') },
    { value: '!~', label: '!~', desc: t('metrics.operators.nregex', 'Regex not match') },
    { value: '>', label: '>', desc: t('metrics.operators.gt', 'Greater than') },
    { value: '<', label: '<', desc: t('metrics.operators.lt', 'Less than') },
    { value: '>=', label: '>=', desc: t('metrics.operators.gte', 'Greater or equal') },
    { value: '<=', label: '<=', desc: t('metrics.operators.lte', 'Less or equal') },
  ];

  const { data: labelValues } = useQuery({
    queryKey: ['label-values', filter.label, dateRange],
    queryFn: () => metricsApi.listLabelValues(filter.label, { start: dateRange.start, end: dateRange.end }),
    enabled: !!filter.label && filter.label !== '',
  });

  const filteredLabels = useMemo(() => {
    if (!labelSearch) return availableLabels;
    return availableLabels.filter((l) => l.toLowerCase().includes(labelSearch.toLowerCase()));
  }, [availableLabels, labelSearch]);

  const filteredValues = useMemo(() => {
    const values = labelValues ?? [];
    if (!valueSearch) return values;
    return values.filter((v) => v.toLowerCase().includes(valueSearch.toLowerCase()));
  }, [labelValues, valueSearch]);

  useEffect(() => {
    function handleClickOutside(event: MouseEvent) {
      if (labelRef.current && !labelRef.current.contains(event.target as Node)) {
        setShowLabelDropdown(false);
      }
      if (valueRef.current && !valueRef.current.contains(event.target as Node)) {
        setShowValueDropdown(false);
      }
    }
    document.addEventListener('mousedown', handleClickOutside);
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, []);

  return (
    <div className="flex items-center gap-2">
      {/* Label selector */}
      <div className="relative" ref={labelRef}>
        <button
          onClick={() => setShowLabelDropdown(!showLabelDropdown)}
          className="flex items-center gap-1 px-3 py-1.5 bg-white border border-slate-300 rounded text-sm text-slate-700 hover:bg-slate-50 hover:border-slate-400 min-w-[120px]"
        >
          {filter.label || t('metrics.selectLabel', 'Select label')}
          <ChevronDown className="w-3 h-3 ml-auto text-slate-400" />
        </button>
        {showLabelDropdown && (
          <div className="absolute top-full left-0 mt-1 w-48 bg-white border border-slate-200 rounded-lg shadow-lg z-50 max-h-60 overflow-hidden">
            <div className="p-2 border-b border-slate-200">
              <input
                type="text"
                value={labelSearch}
                onChange={(e) => setLabelSearch(e.target.value)}
                placeholder={t('metrics.searchLabels', 'Search...')}
                className="w-full px-2 py-1 text-sm bg-slate-50 border border-slate-300 rounded text-slate-700 placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500"
                autoFocus
              />
            </div>
            <div className="max-h-44 overflow-y-auto">
              {filteredLabels.map((label) => (
                <button
                  key={label}
                  onClick={() => {
                    onUpdate({ ...filter, label, value: '' });
                    setLabelSearch('');
                    setValueSearch('');
                    setShowLabelDropdown(false);
                  }}
                  className="w-full px-3 py-1.5 text-left text-sm hover:bg-slate-50 text-slate-700"
                >
                  {label}
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      {/* Operator selector - native select style matching metric selector */}
      <div className="relative">
        <select
          value={filter.operator}
          onChange={(e) => onUpdate({ ...filter, operator: e.target.value as FilterOperator })}
          className="appearance-none bg-white border border-slate-300 text-slate-700 text-sm rounded px-3 py-1.5 pr-8 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500 font-mono min-w-[70px]"
        >
          {operatorOptions.map((op) => (
            <option key={op.value} value={op.value}>
              {op.label} {op.desc}
            </option>
          ))}
        </select>
        <ChevronDown className="absolute right-2 top-1/2 -translate-y-1/2 w-4 h-4 text-slate-400 pointer-events-none" />
      </div>

      {/* Value input */}
      <div className="relative flex-1" ref={valueRef}>
        <input
          type="text"
          value={valueSearch}
          onChange={(e) => {
            setValueSearch(e.target.value);
            onUpdate({ ...filter, value: e.target.value });
          }}
          onFocus={() => filter.label && setShowValueDropdown(true)}
          placeholder={
            filter.label
              ? t('metrics.enterValue', 'Enter value')
              : t('metrics.selectLabelFirst', 'Select label first')
          }
          disabled={!filter.label}
          className="w-full px-3 py-1.5 text-sm bg-white border border-slate-300 rounded text-slate-700 placeholder-slate-400 outline-none focus:border-primary-500 focus:ring-1 focus:ring-primary-500 disabled:opacity-50 disabled:bg-slate-50 font-mono"
        />
        {showValueDropdown && filter.label && filteredValues.length > 0 && (
          <div className="absolute top-full left-0 right-0 mt-1 bg-white border border-slate-200 rounded-lg shadow-lg z-50 max-h-48 overflow-y-auto">
            {filteredValues.slice(0, 50).map((value) => (
              <button
                key={value}
                onClick={() => {
                  onUpdate({ ...filter, value });
                  setValueSearch(value);
                  setShowValueDropdown(false);
                }}
                className="w-full px-3 py-1.5 text-left text-sm hover:bg-slate-50 text-slate-700 font-mono"
              >
                {value}
              </button>
            ))}
          </div>
        )}
      </div>

      {/* Remove button */}
      <button
        onClick={onRemove}
        className="p-1.5 text-slate-400 hover:text-error-500 hover:bg-slate-100 rounded transition-colors"
        title={t('common.delete')}
      >
        <X className="w-4 h-4" />
      </button>
    </div>
  );
}
