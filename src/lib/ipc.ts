import { invoke } from '@tauri-apps/api/core';
import type { AppInfo, PlatformCapabilities, SessionSnapshot } from '../types/foundation';

export const getAppInfo = () => invoke<AppInfo>('get_app_info');
export const getPlatformCapabilities = () =>
  invoke<PlatformCapabilities>('get_platform_capabilities');
export const getSessionState = () => invoke<SessionSnapshot>('get_session_state');
