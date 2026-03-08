import { useTranslation } from 'react-i18next';
import { Globe } from 'lucide-react';
import { HeaderWorkspaceSelector } from './HeaderWorkspaceSelector';

export function Header() {
  const { t, i18n } = useTranslation();

  const toggleLanguage = () => {
    const newLang = i18n.language === 'zh' ? 'en' : 'zh';
    i18n.changeLanguage(newLang);
  };

  return (
    <header className="bg-white border-b border-slate-200 px-6 py-4 flex-shrink-0 shadow-sm">
      <div className="flex justify-between items-center">
        {/* Left: Workspace Selector */}
        <HeaderWorkspaceSelector />

        {/* Right: Actions */}
        <div className="flex items-center gap-3">
          {/* Language Switcher */}
          <button
            onClick={toggleLanguage}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-50 border border-slate-200 hover:bg-slate-100 transition-colors text-slate-600 text-sm font-medium"
            title={t('settings.selectLanguage')}
          >
            <Globe size={16} />
            <span>{i18n.language === 'zh' ? '中文' : 'EN'}</span>
          </button>
        </div>
      </div>
    </header>
  );
}
