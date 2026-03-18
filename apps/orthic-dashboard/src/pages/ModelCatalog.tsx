import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery } from '@tanstack/react-query';
import { modelCatalogApi, ModelCatalogEntry } from '@/api/console';
import { Card, EmptyState, Pagination } from '@/components/ui';
import { ProviderIcon } from '@/components/icons/ProviderIcon';
import {
  Search,
  RefreshCw,
  Database,
  Eye,
  Wrench,
  Radio,
  X,
  FileQuestion,
} from 'lucide-react';

type Currency = 'USD' | 'CNY';

export function ModelCatalogPage() {
  const { t } = useTranslation();
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [providerFilter, setProviderFilter] = useState<string>('');
  const [modeFilter, setModeFilter] = useState<string>('');
  const [visionOnly, setVisionOnly] = useState(false);
  const [functionCallingOnly, setFunctionCallingOnly] = useState(false);
  const [page, setPage] = useState(1);
  const perPage = 25;
  const [currency, setCurrency] = useState<Currency>(() =>
    (localStorage.getItem('orthic_currency') as Currency) || 'USD'
  );

  const { data: exchangeRates } = useQuery({
    queryKey: ['exchange-rates'],
    queryFn: () => modelCatalogApi.getExchangeRates(),
    staleTime: 3600000, // 1 hour
    retry: 1,
  });

  const rate = exchangeRates?.usd_cny ?? 7.23;


  useEffect(() => {
    const timer = setTimeout(() => {
      setDebouncedSearch(search);
      setPage(1);
    }, 300);
    return () => clearTimeout(timer);
  }, [search]);

  // Reset page when filters change
  useEffect(() => {
    setPage(1);
  }, [providerFilter, modeFilter, visionOnly, functionCallingOnly]);

  const { data: filters } = useQuery({
    queryKey: ['model-catalog-filters'],
    queryFn: () => modelCatalogApi.getFilters(),
    staleTime: 300000,
  });

  const { data, isLoading, refetch, isFetching } = useQuery({
    queryKey: ['model-catalog', page, perPage, providerFilter, modeFilter, debouncedSearch, visionOnly, functionCallingOnly],
    queryFn: () =>
      modelCatalogApi.list({
        page,
        per_page: perPage,
        ...(providerFilter && { provider_type: providerFilter }),
        ...(modeFilter && { mode: modeFilter }),
        ...(debouncedSearch && { search: debouncedSearch }),
        ...(visionOnly && { supports_vision: true }),
        ...(functionCallingOnly && { supports_function_calling: true }),
      }),
  });

  const models = data?.data ?? [];
  const totalPages = data?.total_pages ?? 0;
  const total = data?.total ?? 0;

  const hasActiveFilters = providerFilter || modeFilter || visionOnly || functionCallingOnly || debouncedSearch;

  const clearFilters = () => {
    setSearch('');
    setDebouncedSearch('');
    setProviderFilter('');
    setModeFilter('');
    setVisionOnly(false);
    setFunctionCallingOnly(false);
    setPage(1);
  };

  return (
    <div className="space-y-6">
      {/* Header */}
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="p-2 bg-indigo-50 rounded-xl">
            <Database className="h-6 w-6 text-indigo-600" />
          </div>
          <div>
            <h1 className="text-2xl font-bold text-slate-900">
              {t('modelCatalog.title', 'Model Catalog')}
            </h1>
            <p className="text-sm text-slate-500">
              {t('modelCatalog.description', '{{count}} models from {{providers}} providers', {
                count: filters?.total_models ?? 0,
                providers: filters?.provider_types?.length ?? 0,
              })}
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          {/* Currency toggle */}
          <div className="inline-flex rounded-lg border border-slate-200 bg-white p-0.5">
            <button
              onClick={() => { setCurrency('USD'); localStorage.setItem('orthic_currency', 'USD'); }}
              className={`px-2.5 py-1.5 text-xs font-medium rounded-md transition-colors ${
                currency === 'USD'
                  ? 'bg-indigo-600 text-white shadow-sm'
                  : 'text-slate-500 hover:text-slate-700'
              }`}
            >
              $ USD
            </button>
            <button
              onClick={() => { setCurrency('CNY'); localStorage.setItem('orthic_currency', 'CNY'); }}
              className={`px-2.5 py-1.5 text-xs font-medium rounded-md transition-colors ${
                currency === 'CNY'
                  ? 'bg-indigo-600 text-white shadow-sm'
                  : 'text-slate-500 hover:text-slate-700'
              }`}
            >
              ¥ CNY
            </button>
          </div>

          <button
            onClick={() => refetch()}
            disabled={isFetching}
            className="flex items-center gap-2 px-3 py-2 text-sm text-slate-600 hover:text-slate-900 bg-white border border-slate-200 rounded-lg hover:bg-slate-50 transition-colors"
          >
            <RefreshCw className={`h-4 w-4 ${isFetching ? 'animate-spin' : ''}`} />
            {t('common.refresh')}
          </button>
        </div>
      </div>

      {/* Filters */}
      <Card className="p-4">
        <div className="flex flex-wrap items-center gap-3">
          {/* Search */}
          <div className="relative flex-1 min-w-[200px]">
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 h-4 w-4 text-slate-400" />
            <input
              type="text"
              placeholder={t('modelCatalog.searchPlaceholder', 'Search models...')}
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              className="w-full pl-9 pr-3 py-2 text-sm border border-slate-200 rounded-lg focus:outline-none focus:ring-2 focus:ring-indigo-500 focus:border-transparent"
            />
          </div>

          {/* Provider filter */}
          <select
            value={providerFilter}
            onChange={(e) => setProviderFilter(e.target.value)}
            className="px-3 py-2 text-sm border border-slate-200 rounded-lg focus:outline-none focus:ring-2 focus:ring-indigo-500 bg-white"
          >
            <option value="">{t('modelCatalog.allProviders', 'All Providers')}</option>
            {filters?.provider_types?.map((pt) => (
              <option key={pt} value={pt}>{pt}</option>
            ))}
          </select>

          {/* Mode filter */}
          <select
            value={modeFilter}
            onChange={(e) => setModeFilter(e.target.value)}
            className="px-3 py-2 text-sm border border-slate-200 rounded-lg focus:outline-none focus:ring-2 focus:ring-indigo-500 bg-white"
          >
            <option value="">{t('modelCatalog.allModes', 'All Modes')}</option>
            {filters?.modes?.map((m) => (
              <option key={m} value={m}>{m}</option>
            ))}
          </select>

          {/* Capability toggles */}
          <button
            onClick={() => setVisionOnly(!visionOnly)}
            className={`flex items-center gap-1.5 px-3 py-2 text-sm rounded-lg border transition-colors ${
              visionOnly
                ? 'bg-indigo-50 border-indigo-200 text-indigo-700'
                : 'border-slate-200 text-slate-600 hover:bg-slate-50'
            }`}
          >
            <Eye className="h-3.5 w-3.5" />
            {t('modelCatalog.vision', 'Vision')}
          </button>

          <button
            onClick={() => setFunctionCallingOnly(!functionCallingOnly)}
            className={`flex items-center gap-1.5 px-3 py-2 text-sm rounded-lg border transition-colors ${
              functionCallingOnly
                ? 'bg-indigo-50 border-indigo-200 text-indigo-700'
                : 'border-slate-200 text-slate-600 hover:bg-slate-50'
            }`}
          >
            <Wrench className="h-3.5 w-3.5" />
            {t('modelCatalog.functionCalling', 'Tools')}
          </button>

          {hasActiveFilters && (
            <button
              onClick={clearFilters}
              className="flex items-center gap-1 px-3 py-2 text-sm text-rose-600 hover:text-rose-700 hover:bg-rose-50 rounded-lg transition-colors"
            >
              <X className="h-3.5 w-3.5" />
              {t('common.clearAll')}
            </button>
          )}
        </div>
      </Card>

      {/* Table */}
      <Card className="overflow-hidden">
        <div className="overflow-x-auto">
          <table className="w-full text-sm">
            <thead>
              <tr className="border-b border-slate-100 bg-slate-50/50">
                <th className="text-left px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.model', 'Model')}
                </th>
                <th className="text-left px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.provider', 'Provider')}
                </th>
                <th className="text-left px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.mode', 'Mode')}
                </th>
                <th className="text-right px-4 py-3 font-medium text-slate-600">
                  {currency === 'USD' ? t('modelCatalog.col.inputCost', 'Input $/1M') : 'Input ¥/1M'}
                </th>
                <th className="text-right px-4 py-3 font-medium text-slate-600">
                  {currency === 'USD' ? t('modelCatalog.col.outputCost', 'Output $/1M') : 'Output ¥/1M'}
                </th>
                <th className="text-right px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.maxInput', 'Max Input')}
                </th>
                <th className="text-right px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.maxOutput', 'Max Output')}
                </th>
                <th className="text-center px-4 py-3 font-medium text-slate-600">
                  {t('modelCatalog.col.capabilities', 'Capabilities')}
                </th>
              </tr>
            </thead>
            <tbody>
              {isLoading ? (
                Array.from({ length: 6 }).map((_, i) => (
                  <tr key={i} className="border-b border-slate-50">
                    <td className="px-4 py-3"><div className="h-4 w-40 bg-slate-100 rounded animate-pulse" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-24 bg-slate-100 rounded animate-pulse" /></td>
                    <td className="px-4 py-3"><div className="h-5 w-16 bg-slate-100 rounded animate-pulse" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-14 bg-slate-100 rounded animate-pulse ml-auto" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-14 bg-slate-100 rounded animate-pulse ml-auto" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-10 bg-slate-100 rounded animate-pulse ml-auto" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-10 bg-slate-100 rounded animate-pulse ml-auto" /></td>
                    <td className="px-4 py-3"><div className="h-4 w-16 bg-slate-100 rounded animate-pulse mx-auto" /></td>
                  </tr>
                ))
              ) : models.length === 0 ? (
                <tr>
                  <td colSpan={8}>
                    <EmptyState
                      icon={<FileQuestion className="h-12 w-12" />}
                      title={t('modelCatalog.noResults', 'No models found')}
                      description={t('modelCatalog.noResultsDesc', 'Try adjusting your search or filters')}
                    />
                  </td>
                </tr>
              ) : (
                models.map((model) => (
                  <ModelRow key={`${model.provider_type}-${model.model_id}-${model.mode}`} model={model} currency={currency} rate={rate} />
                ))
              )}
            </tbody>
          </table>
        </div>

        <Pagination page={page} totalPages={totalPages} total={total} perPage={perPage} onChange={setPage} />
      </Card>

      {/* Exchange rate footnote */}
      {currency === 'CNY' && exchangeRates && (
        <p className="text-xs text-slate-400 text-right">
          {t('modelCatalog.exchangeRate', '汇率: 1 USD ≈ {{rate}} CNY, 更新于 {{date}}, 来源: {{source}}', {
            rate: exchangeRates.usd_cny.toFixed(4),
            date: exchangeRates.updated_at,
            source: exchangeRates.source,
          })}
        </p>
      )}
    </div>
  );
}

function ModelRow({ model, currency, rate }: { model: ModelCatalogEntry; currency: Currency; rate: number }) {
  return (
    <tr className="border-b border-slate-50 hover:bg-slate-50/50 transition-colors">
      <td className="px-4 py-3">
        <span className="font-mono text-xs text-slate-900">{model.model_id}</span>
      </td>
      <td className="px-4 py-3">
        <div className="flex items-center gap-2">
          <ProviderIcon provider={model.provider_type} size="sm" />
          <span className="text-slate-700">{model.provider_type}</span>
        </div>
      </td>
      <td className="px-4 py-3">
        <ModeBadge mode={model.mode} />
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs">
        {formatCost(model.input_cost_per_million_tokens, currency, rate)}
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs">
        {formatCost(model.output_cost_per_million_tokens, currency, rate)}
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs text-slate-600">
        {formatTokens(model.max_input_tokens)}
      </td>
      <td className="px-4 py-3 text-right font-mono text-xs text-slate-600">
        {formatTokens(model.max_output_tokens)}
      </td>
      <td className="px-4 py-3">
        <div className="flex items-center justify-center gap-1.5">
          {model.supports_vision && (
            <span title="Vision" className="p-1 rounded bg-purple-50 text-purple-600">
              <Eye className="h-3.5 w-3.5" />
            </span>
          )}
          {model.supports_function_calling && (
            <span title="Function Calling" className="p-1 rounded bg-amber-50 text-amber-600">
              <Wrench className="h-3.5 w-3.5" />
            </span>
          )}
          {model.supports_streaming && (
            <span title="Streaming" className="p-1 rounded bg-emerald-50 text-emerald-600">
              <Radio className="h-3.5 w-3.5" />
            </span>
          )}
        </div>
      </td>
    </tr>
  );
}

const MODE_COLORS: Record<string, string> = {
  chat: 'bg-blue-50 text-blue-700',
  completion: 'bg-slate-50 text-slate-700',
  embedding: 'bg-violet-50 text-violet-700',
  image_generation: 'bg-pink-50 text-pink-700',
  audio_transcription: 'bg-amber-50 text-amber-700',
  audio_speech: 'bg-orange-50 text-orange-700',
  moderation: 'bg-rose-50 text-rose-700',
  rerank: 'bg-teal-50 text-teal-700',
};

function ModeBadge({ mode }: { mode: string }) {
  const colorClass = MODE_COLORS[mode] ?? 'bg-slate-50 text-slate-600';
  return (
    <span className={`inline-flex items-center px-2 py-0.5 rounded text-xs font-medium ${colorClass}`}>
      {mode.replace(/_/g, ' ')}
    </span>
  );
}

function formatCost(cost: number, currency: Currency = 'USD', rate: number = 1): string {
  if (cost === 0) return '-';
  const symbol = currency === 'USD' ? '$' : '¥';
  const value = currency === 'USD' ? cost : cost * rate;
  if (value < 0.01) return `${symbol}${value.toFixed(4)}`;
  return `${symbol}${value.toFixed(2)}`;
}

function formatTokens(tokens: number): string {
  if (tokens === 0) return '-';
  if (tokens >= 1_000_000) return `${(tokens / 1_000_000).toFixed(1)}M`;
  if (tokens >= 1_000) return `${(tokens / 1_000).toFixed(0)}K`;
  return tokens.toString();
}
