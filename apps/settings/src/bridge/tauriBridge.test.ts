import { invoke } from '@tauri-apps/api/core';
import { expect, test, vi } from 'vitest';
import { TauriSettingsBridge } from './tauriBridge';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));

test('giữ nguyên thông điệp lỗi dạng chuỗi từ Tauri', async () => {
  vi.mocked(invoke).mockRejectedValue('macOS đang chặn XONE Type tự khởi động.');
  const failure = new TauriSettingsBridge().updateConfig({ autostart: true });
  await expect(failure).rejects.toBeInstanceOf(Error);
  await expect(failure).rejects.toThrow('macOS đang chặn XONE Type tự khởi động.');
});
