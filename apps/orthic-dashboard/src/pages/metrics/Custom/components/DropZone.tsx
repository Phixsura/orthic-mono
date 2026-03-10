/**
 * DropZone - Drop zone for inserting elements between other elements
 *
 * Unified drop zone that works with any dashboard element (row or panel)
 * Simplified version that doesn't interfere with react-grid-layout
 */

import { useState, useCallback } from 'react';
import { useTranslation } from 'react-i18next';
import { cn } from '@/lib/utils';

interface DropZoneProps {
  targetY: number;
  onDropPanel: (elementId: string) => void;
}

export function DropZone({ targetY, onDropPanel }: DropZoneProps) {
  const { t } = useTranslation();
  const [isDragOver, setIsDragOver] = useState(false);

  const handleDragOver = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    const hasElementId = e.dataTransfer.types.includes('application/element-id');
    const hasPanelId = e.dataTransfer.types.includes('application/panel-id');
    if (hasElementId || hasPanelId) {
      setIsDragOver(true);
      e.dataTransfer.dropEffect = 'move';
    }
  }, []);

  const handleDragLeave = useCallback((e: React.DragEvent) => {
    e.preventDefault();
    e.stopPropagation();
    setIsDragOver(false);
  }, []);

  const handleDrop = useCallback(
    (e: React.DragEvent) => {
      e.preventDefault();
      e.stopPropagation();
      setIsDragOver(false);

      const elementId = e.dataTransfer.getData('application/element-id') ||
                       e.dataTransfer.getData('application/panel-id');

      if (elementId) {
        onDropPanel(elementId);
      }
    },
    [targetY, onDropPanel]
  );

  return (
    <div
      className={cn(
        'transition-all duration-150 rounded-lg mx-1',
        isDragOver
          ? 'h-12 bg-indigo-50 border-2 border-dashed border-indigo-400'
          : 'h-1 bg-transparent hover:bg-slate-200'
      )}
      onDragOver={handleDragOver}
      onDragLeave={handleDragLeave}
      onDrop={handleDrop}
    >
      {isDragOver && (
        <div className="h-full flex items-center justify-center">
          <span className="text-xs font-medium text-indigo-600">{t('dashboard.dropHere')}</span>
        </div>
      )}
    </div>
  );
}
