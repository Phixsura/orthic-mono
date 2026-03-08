import React from 'react';

export function ChartCard({
  title,
  subtitle,
  children,
  height = 280,
  loading = false,
}: {
  title: string;
  subtitle?: string;
  children: React.ReactNode;
  height?: number;
  loading?: boolean;
}) {
  return (
    <div className="bg-white rounded-xl border border-slate-200 p-4 hover:shadow-md transition-shadow">
      <div className="mb-3">
        <h4 className="text-sm font-semibold text-slate-700">{title}</h4>
        {subtitle && <p className="text-xs text-slate-500 mt-0.5">{subtitle}</p>}
      </div>
      {loading ? (
        <div className="animate-pulse" style={{ height }}>
          <div className="h-full bg-slate-100 rounded" />
        </div>
      ) : (
        <div style={{ height }}>{children}</div>
      )}
    </div>
  );
}
