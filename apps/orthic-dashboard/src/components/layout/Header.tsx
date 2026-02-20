import { useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Bell, Search, Download, Globe } from 'lucide-react';
import { cn } from '@/lib/utils';
import { HeaderWorkspaceSelector } from './HeaderWorkspaceSelector';

export function Header() {
  const { t, i18n } = useTranslation();
  const [searchFocused, setSearchFocused] = useState(false);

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
          {/* Search Bar */}
          <div
            className={cn(
              'relative transition-all duration-300',
              searchFocused ? 'w-80' : 'w-64'
            )}
          >
            <Search className="absolute left-3 top-1/2 -translate-y-1/2 text-slate-400 w-4 h-4" />
            <input
              type="text"
              placeholder={t('header.searchPlaceholder')}
              className="w-full pl-9 pr-4 py-2 border border-slate-200 rounded-lg text-sm focus:ring-2 focus:ring-indigo-500 outline-none bg-slate-50 focus:bg-white transition-colors"
              onFocus={() => setSearchFocused(true)}
              onBlur={() => setSearchFocused(false)}
            />
          </div>

          {/* Language Switcher */}
          <button
            onClick={toggleLanguage}
            className="flex items-center gap-1.5 px-3 py-2 rounded-lg bg-slate-50 border border-slate-200 hover:bg-slate-100 transition-colors text-slate-600 text-sm font-medium"
            title={t('settings.selectLanguage')}
          >
            <Globe size={16} />
            <span>{i18n.language === 'zh' ? '中文' : 'EN'}</span>
          </button>

          {/* Notification Button */}
          <button className="relative p-2.5 rounded-lg bg-slate-50 border border-slate-200 hover:bg-slate-100 transition-colors text-slate-600">
            <Bell size={18} />
            {/* Notification indicator */}
            <span className="absolute top-1.5 right-1.5 w-2 h-2 bg-rose-500 rounded-full" />
          </button>

          {/* Export Button */}
          <button className="flex items-center gap-2 px-3 py-2 bg-indigo-600 text-white rounded-lg hover:bg-indigo-700 text-sm font-medium shadow-sm transition-colors">
            <Download className="w-4 h-4" />
            <span>{t('common.exportReport')}</span>
          </button>
        </div>
      </div>
    </header>
  );
}
