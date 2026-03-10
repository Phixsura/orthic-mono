// TODO: The theme system is vestigial - only AURORA_DARK_THEME is used.
// Either fully implement light/dark mode switching or remove theme infrastructure entirely.

export interface Theme {
  mode: 'light' | 'dark';
  accent_gradient: string;
  accent_color: string;
  border_base: string;
  text_primary: string;
  text_secondary: string;
  text_tertiary: string;
  card_bg: string;
  sidebar_item_hover: string;
  sidebar_item_active: string;
  tag_bg: string;
}

export const AURORA_DARK_THEME: Theme = {
  mode: 'dark',
  accent_gradient: 'from-violet-500 to-fuchsia-500',
  accent_color: 'text-violet-400',
  border_base: 'border-white/10',
  text_primary: 'text-zinc-100',
  text_secondary: 'text-zinc-400',
  text_tertiary: 'text-zinc-500',
  card_bg: 'bg-zinc-900/50',
  sidebar_item_hover: 'hover:bg-white/5',
  sidebar_item_active: 'bg-white/10',
  tag_bg: 'bg-white/5',
};
