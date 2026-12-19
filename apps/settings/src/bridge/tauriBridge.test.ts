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

test('gửi đúng tên lệnh và tham số M3b sang Tauri', async () => {
  vi.mocked(invoke).mockResolvedValue(undefined);
  const bridge = new TauriSettingsBridge();

  await bridge.addException('rust', 'english');
  expect(invoke).toHaveBeenCalledWith('add_exception', { word: 'rust', winner: 'english' });

  await bridge.setAppState('com.apple.Notes', false);
  expect(invoke).toHaveBeenCalledWith('set_app_state', {
    appId: 'com.apple.Notes',
    enabled: false,
  });

  await bridge.clearAppStates();
  expect(invoke).toHaveBeenCalledWith('clear_app_states', undefined);

  await bridge.openExternalLink('github');
  expect(invoke).toHaveBeenCalledWith('open_external_link', { key: 'github' });

  await bridge.openSystemPane('accessibility');
  expect(invoke).toHaveBeenCalledWith('open_system_pane', { pane: 'accessibility' });

  await bridge.insertSymbol('u_2764_fe0f', 0);
  expect(invoke).toHaveBeenCalledWith('insert_symbol', {
    symbolId: 'u_2764_fe0f',
    skinTone: 0,
  });

  await bridge.getStickerAsset('be-phim-cam-on', 'webp');
  expect(invoke).toHaveBeenCalledWith('get_sticker_asset', {
    stickerId: 'be-phim-cam-on',
    kind: 'webp',
  });

  await bridge.insertSticker('be-phim-cam-on', true);
  expect(invoke).toHaveBeenCalledWith('insert_sticker', {
    stickerId: 'be-phim-cam-on',
    animated: true,
  });

  await bridge.setStickerAnimated(false);
  expect(invoke).toHaveBeenCalledWith('set_sticker_animated', { animated: false });

  await bridge.searchSymbols('pho', 'food', 2, 50);
  expect(invoke).toHaveBeenCalledWith('search_symbols', {
    query: 'pho',
    groupId: 'food',
    skinTone: 2,
    limit: 50,
  });

  await bridge.dismissPicker();
  expect(invoke).toHaveBeenCalledWith('dismiss_picker', undefined);
});
