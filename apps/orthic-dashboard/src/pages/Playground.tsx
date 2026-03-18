import { useTranslation } from 'react-i18next';
import { RealRequestPage } from './playground/RealRequest';

export function PlaygroundPage() {
  const { t } = useTranslation();

  return (
    <div className="space-y-6">
      <div>
        <h1 className="text-2xl font-bold text-slate-900">{t('playground.title')}</h1>
        <p className="text-slate-500 mt-1">{t('playground.subtitle')}</p>
      </div>
      <RealRequestPage />
    </div>
  );
}
