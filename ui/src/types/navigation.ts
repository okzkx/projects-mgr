import type { NavigationTarget } from './files';
import type { ThemeId } from './workspace';

export interface NavStateDto {
  canBack: boolean;
  canForward: boolean;
  len: number;
  current: NavigationTarget | null;
}

export interface NavMoveResultDto {
  target: NavigationTarget | null;
  state: NavStateDto;
}

export interface PaletteQueryReq {
  query: string;
  activeProject?: string | null;
}

export type PaletteActionDto =
  | { kind: 'navigate'; target: NavigationTarget }
  | { kind: 'toggle_sidebar' }
  | { kind: 'toggle_chat_drawer' }
  | { kind: 'toggle_split_files' }
  | { kind: 'refresh_all' }
  | { kind: 'fetch_all' }
  | { kind: 'pull_all' }
  | { kind: 'push_all' }
  | { kind: 'open_add_project' }
  | { kind: 'open_clone_repo' }
  | { kind: 'open_settings' }
  | { kind: 'open_shortcuts' }
  | { kind: 'switch_theme'; theme_id: ThemeId }
  | { kind: 'open_quick_open' }
  | { kind: 'open_content_search' }
  | { kind: 'zoom_in' }
  | { kind: 'zoom_out' }
  | { kind: 'zoom_reset' };

export interface PaletteEntryDto {
  category: string;
  title: string;
  subtitle: string;
  shortcut: string | null;
  action: PaletteActionDto;
}

export interface ShortcutEntryDto {
  id: string;
  binding: string;
  displayKeys: string;
  label: string;
  category: string;
  embeddedSafe: boolean;
}
