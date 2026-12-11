import type { SettingsContribution } from "../app/contributions";

/** The plugin host adds no desktop/Web/SaaS settings cards. */
export function useHostSettingsContributions(_options: { onImageGenerationEnabledChange?: (enabled: boolean) => void } = {}): readonly SettingsContribution[] {
  return [];
}
