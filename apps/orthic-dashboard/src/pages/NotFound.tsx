import { useNavigate } from 'react-router-dom';
import { useTranslation } from 'react-i18next';

export function NotFoundPage() {
  const navigate = useNavigate();
  const { t } = useTranslation();

  return (
    <div className="flex min-h-[60vh] flex-col items-center justify-center text-center">
      <h1 className="text-6xl font-bold text-gray-900 dark:text-gray-100">404</h1>
      <p className="mt-4 text-lg text-gray-600 dark:text-gray-400">
        {t('common.pageNotFound', 'Page not found')}
      </p>
      <p className="mt-2 text-sm text-gray-500 dark:text-gray-500">
        {t('common.pageNotFoundDescription', 'The page you are looking for does not exist or has been moved.')}
      </p>
      <button
        onClick={() => navigate('/metrics')}
        className="mt-8 rounded-lg bg-primary-600 px-6 py-2.5 text-sm font-medium text-white hover:bg-primary-700 transition-colors"
      >
        {t('common.goHome', 'Go to Dashboard')}
      </button>
    </div>
  );
}
