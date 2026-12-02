import { useCallback, useSyncExternalStore } from 'react';
import { getAppThemeController, type ThemePreference, type ThemeState } from './theme.ts';

export type UseThemeResult = ThemeState & {
  setPreference: (next: ThemePreference) => void;
};

export function useTheme(): UseThemeResult {
  const controller = getAppThemeController();
  const state = useSyncExternalStore(controller.subscribe, controller.getState, controller.getState);
  const setPreference = useCallback(
    (next: ThemePreference) => {
      controller.setPreference(next);
    },
    [controller],
  );
  return { ...state, setPreference };
}
