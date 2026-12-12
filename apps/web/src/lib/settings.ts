/** Everything stored on this device. The look (theme .. wallpaper) is handed to the turbothemes engine by lib/appearance.ts. */
export interface DeviceSettings {
  theme: string;
  ui: string;
  layout: string;
  glass: 'regular' | 'clear';
  wallpaper: boolean;
  wallpaperCustom: boolean;
  wallpaperDarkness: number;
  /** Recipes: show the amounts (in the ingredient list and inside the method). Off = names only. */
  showQuantities: boolean;
  /** Recipes: how amounts are shown. "original" as written, "metric-cups" (oz and lb become g, cups stay), "metric-grams" (and cups of flour, sugar, butter, oats become g). */
  unitMode: 'original' | 'metric-cups' | 'metric-grams';
  /** Recipes: show the amounts that sit next to an ingredient inside the method ("add 175 g bacon"). Independent of the ingredient list's own amounts. */
  stepQuantities: boolean;
  /** Feedback toolbar: draw and note on the app, send to a private repo. */
  feedbackOn: boolean;
  feedbackRepo: string;
  feedbackToken: string;
  /** Theme test options (Settings > Appearance > Theme updates): the liquid-glass kit's popups and menu. */
  kitPopups: boolean;
  kitMenus: boolean;
  /** Timers: play the beeps when one rings (the buzz and the message stay). */
  timerSound: boolean;
  /** Easy mode: the simplest screens (big controls, few choices, advanced things hidden). Off by default. */
  easyMode: boolean;
  /** Pantry rows show where an item is kept (opt-in; the kitchen view uses places either way). */
  showPlaces: boolean;
  /** Android app only, opt-in: a notification when someone else changes the shopping list. */
  listNotifications: boolean;
  /** Shopping: the shop layout the list is ordered by (null = the default order). */
  storeId: number | null;
  themeUpdates: boolean;
  themesToken: string;
  /** '' = the server that served this page (the normal case); otherwise the address of another server (the Android app). */
  serverUrl: string;
  token: string;
  /** Cloudflare Access service token (cloudflare-access module): sent on every request when the server sits behind Access. */
  cfAccessId: string;
  cfAccessSecret: string;
}

export const DEFAULT_SETTINGS: DeviceSettings = {
  theme: 'auto', ui: 'auto', layout: 'side', glass: 'regular', wallpaper: false, wallpaperCustom: false, wallpaperDarkness: 0.35,
  showQuantities: true, unitMode: 'original', storeId: null, showPlaces: false, easyMode: false, stepQuantities: true, kitPopups: false, kitMenus: false, feedbackOn: false, feedbackRepo: 'TurboNZL/turbofeedback', feedbackToken: '', timerSound: true, listNotifications: false, themeUpdates: true, themesToken: '', serverUrl: '', token: '', cfAccessId: '', cfAccessSecret: '',
};

const KEY = 'turbopantry.settings';

export function loadSettings(): DeviceSettings {
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<DeviceSettings>;
    return { ...DEFAULT_SETTINGS, ...saved };
  }
  catch { return { ...DEFAULT_SETTINGS }; }
}

export function saveSettings(s: DeviceSettings) {
  try { localStorage.setItem(KEY, JSON.stringify(s)); } catch { /* private mode or full: the settings just do not persist */ }
}
