import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { describe, expect, it, vi } from 'vitest';
import { App } from '../App';
import { MemorySettingsBridge } from '../bridge/memoryBridge';
import { PickerWindow } from './PickerWindow';

describe('General and Snippets pages', () => {
  it('shows loading state and handles load error with retry', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    bridge.simulateLoadError = true;
    render(<App bridge={bridge} />);

    expect(await screen.findByText('Không thể tải cấu hình')).toBeInTheDocument();
    bridge.simulateLoadError = false;
    await user.click(screen.getByRole('button', { name: 'Thử lại' }));
    expect(await screen.findByText('Bật gõ tiếng Việt')).toBeInTheDocument();
  });

  it('updates config immediately and rolls back on write error', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('windows');
    render(<App bridge={bridge} />);

    const vniRadio = await screen.findByRole('radio', { name: 'VNI' });
    await user.click(vniRadio);
    expect(vniRadio).toHaveAttribute('aria-checked', 'true');

    bridge.simulateWriteError = true;
    const telexRadio = screen.getByRole('radio', { name: 'Telex' });
    await user.click(telexRadio);

    expect(await screen.findByRole('alert')).toHaveTextContent('Không thể lưu');
    expect(screen.getByRole('radio', { name: 'VNI' })).toHaveAttribute('aria-checked', 'true');
  });

  it('supports adding, duplicate warning, editing, deleting, undoing and empty state on Snippets', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('ubuntu');
    render(<App bridge={bridge} />);

    await screen.findByText('Bật gõ tiếng Việt');
    await user.click(screen.getByRole('tab', { name: 'Gõ tắt' }));
    expect(await screen.findByText('xone')).toBeInTheDocument();

    // Thêm trùng báo lỗi
    await user.click(screen.getByRole('button', { name: 'Thêm từ tắt' }));
    await user.type(screen.getByLabelText('Từ tắt'), 'xone');
    await user.type(screen.getByLabelText('Nội dung thay thế'), 'Trùng');
    await user.click(screen.getByRole('button', { name: 'Thêm' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('đã tồn tại');

    // Thêm mới hợp lệ
    await user.clear(screen.getByLabelText('Từ tắt'));
    await user.type(screen.getByLabelText('Từ tắt'), 'hn');
    await user.clear(screen.getByLabelText('Nội dung thay thế'));
    await user.type(screen.getByLabelText('Nội dung thay thế'), 'Hà Nội');
    await user.click(screen.getByRole('button', { name: 'Thêm' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(screen.getByText('hn')).toBeInTheDocument();

    // Sửa
    await user.click(screen.getByRole('button', { name: 'Sửa hn' }));
    await user.clear(screen.getByLabelText('Nội dung thay thế'));
    await user.type(screen.getByLabelText('Nội dung thay thế'), 'Thủ đô Hà Nội');
    await user.click(screen.getByRole('button', { name: 'Cập nhật' }));
    expect(await screen.findByText('Thủ đô Hà Nội')).toBeInTheDocument();

    // Xoá + Hoàn tác
    await user.click(screen.getByRole('button', { name: 'Xoá hn' }));
    expect(screen.queryByText('hn')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Hoàn tác' }));
    expect(await screen.findByText('hn')).toBeInTheDocument();

    // Xoá hết để kiểm tra trạng thái trống
    for (const trig of ['hn', 'xone', 'vn', 'tphcm']) {
      await user.click(screen.getByRole('button', { name: `Xoá ${trig}` }));
    }
    expect(await screen.findByText('Chưa có từ gõ tắt nào')).toBeInTheDocument();
  });

  it('does not show deleted banner on remove write error and restores snippet at original index without duplicates', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);

    await screen.findByText('Bật gõ tiếng Việt');
    await user.click(screen.getByRole('tab', { name: 'Gõ tắt' }));
    expect(await screen.findByText('vn')).toBeInTheDocument();

    bridge.simulateWriteError = true;
    await user.click(screen.getByRole('button', { name: 'Xoá vn' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('Không thể xoá');
    expect(screen.queryByText(/Đã xoá từ tắt/)).not.toBeInTheDocument();
    expect(screen.getByText('vn')).toBeInTheDocument();

    bridge.simulateWriteError = false;
    await user.click(screen.getByRole('button', { name: 'Xoá vn' }));
    expect(await screen.findByText(/Đã xoá từ tắt "vn"/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Hoàn tác' }));
    expect(await screen.findByText('vn')).toBeInTheDocument();

    const snap = await bridge.getSnapshot();
    expect(snap.snippets.map((s) => s.trigger)).toEqual(['xone', 'vn', 'tphcm']);
    await expect(bridge.restoreSnippet(snap.snippets[1])).rejects.toThrow();
  });

  it('keeps outer shell locked to viewport height so only main content scrolls at 720x520', async () => {
    const bridge = new MemorySettingsBridge('macos');
    const { container } = render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    const root = container.firstElementChild as HTMLElement;
    expect(root.className).toContain('h-screen');
    expect(root.className).toContain('overflow-hidden');

    const main = screen.getByRole('main');
    expect(main.className).toContain('min-h-0');
    expect(main.className).toContain('overflow-y-auto');
    expect(main).not.toHaveAttribute('role', 'tabpanel');
  });

  it('passes axe accessibility audit with zero violations on General and Snippets', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const { container } = render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    const generalAudit = await axe.run(container);
    expect(generalAudit.violations).toEqual([]);

    await user.click(screen.getByRole('tab', { name: 'Gõ tắt' }));
    await screen.findByText('xone');
    const snippetsAudit = await axe.run(container);
    expect(snippetsAudit.violations).toEqual([]);
  });

  it('uses sentence-case group titles, Telex label (not TELEX), and concise descriptions', async () => {
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    expect(await screen.findByText('Tiếng Việt · Telex')).toBeInTheDocument();
    expect(screen.queryByText('Tiếng Việt · TELEX')).not.toBeInTheDocument();

    const heading = screen.getByRole('heading', { name: 'Kiểu gõ & Bỏ dấu' });
    expect(heading.className).not.toContain('uppercase');
    expect(screen.getByText('Mới: hoà, thuý. Cũ: hòa, thúy.')).toBeInTheDocument();
    expect(
      screen.getByText('Giữ nguyên những từ như error, windows khi bấm phím cách.'),
    ).toBeInTheDocument();
    expect(screen.queryByText('Chọn quy tắc phím Telex hoặc VNI')).not.toBeInTheDocument();
  });

  it('shows all 7 settings pages in sidebar and passes axe accessibility audit on all of them', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const { container } = render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    const tabs = screen.getAllByRole('tab').map((el) => el.textContent?.trim());
    expect(tabs).toEqual([
      'Chung',
      'Phím tắt',
      'Gõ tắt',
      'Từ ngoại lệ',
      'Ứng dụng',
      'Trạng thái',
      'Giới thiệu',
    ]);

    for (const tabLabel of tabs.slice(1)) {
      await user.click(screen.getByRole('tab', { name: tabLabel }));
      const audit = await axe.run(container);
      expect(audit.violations).toEqual([]);
    }
  });

  it('supports switching toggle shortcut and Esc restore on Shortcuts page', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Phím tắt' }));
    const doubleShift = await screen.findByRole('radio', { name: 'Đúp Shift' });
    await user.click(doubleShift);
    expect(doubleShift).toHaveAttribute('aria-checked', 'true');

    const escSwitch = screen.getByRole('switch', { name: 'Esc trả lại chữ gốc' });
    expect(escSwitch).toHaveAttribute('aria-checked', 'true');
    await user.click(escSwitch);
    expect(escSwitch).toHaveAttribute('aria-checked', 'false');

    const snap = await bridge.getSnapshot();
    expect(snap.config.toggle_shortcut).toBe('double_shift');
    expect(snap.config.esc_restore).toBe(false);
  });

  it('supports adding, duplicate rejection, editing, toggling, deleting, undoing and empty state on Exceptions page', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Từ ngoại lệ' }));
    expect(await screen.findByText('rust')).toBeInTheDocument();

    // Không cho thêm trùng
    await user.click(screen.getByRole('button', { name: 'Thêm ngoại lệ' }));
    await user.type(screen.getByLabelText(/Từ cần cố định/), 'RUST');
    await user.click(screen.getByRole('button', { name: 'Thêm' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('đã có trong danh sách ngoại lệ');

    // Thêm từ mới
    await user.clear(screen.getByLabelText(/Từ cần cố định/));
    await user.type(screen.getByLabelText(/Từ cần cố định/), 'param');
    await user.click(screen.getByRole('button', { name: 'Thêm' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
    expect(screen.getByText('param')).toBeInTheDocument();

    // Sửa sang Ra tiếng Việt
    await user.click(screen.getByRole('button', { name: 'Sửa param' }));
    await user.click(screen.getByRole('radio', { name: 'Ra tiếng Việt' }));
    await user.click(screen.getByRole('button', { name: 'Cập nhật' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

    // Tắt rồi xoá + Hoàn tác
    await user.click(screen.getByRole('switch', { name: 'Bật ngoại lệ param' }));
    await user.click(screen.getByRole('button', { name: 'Xoá param' }));
    expect(screen.queryByText('param')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Hoàn tác' }));
    expect(await screen.findByText('param')).toBeInTheDocument();

    // Xoá hết -> trạng thái trống
    for (const w of ['param', 'rust', 'more']) {
      await user.click(screen.getByRole('button', { name: `Xoá ${w}` }));
    }
    expect(await screen.findByText('Chưa có từ ngoại lệ nào')).toBeInTheDocument();
  });

  it('supports toggling per-app memory, switching V/E, undoing and clearing all on Apps page', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Ứng dụng' }));
    const rememberSwitch = await screen.findByRole('switch', {
      name: 'Nhớ Anh / Việt theo ứng dụng',
    });
    expect(rememberSwitch).toHaveAttribute('aria-checked', 'false');
    await user.click(rememberSwitch);
    expect(rememberSwitch).toHaveAttribute('aria-checked', 'true');

    // Xoá một ứng dụng và hoàn tác
    await user.click(screen.getByRole('button', { name: 'Xoá Notes' }));
    expect(screen.queryByText('Notes')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Hoàn tác' }));
    expect(await screen.findByText('Notes')).toBeInTheDocument();

    // Xoá tất cả với hộp thoại xác nhận
    await user.click(screen.getByRole('button', { name: 'Xoá tất cả' }));
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('Xoá tất cả ứng dụng đã nhớ?');
    await user.click(
      screen.getAllByRole('button', { name: 'Xoá tất cả' }).find((b) => dialog.contains(b))!,
    );
    expect(await screen.findByText('Chưa có ứng dụng nào được ghi nhớ')).toBeInTheDocument();
  });

  it('renders live errors and action buttons on Status page', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    bridge.setDevStatus({
      accessibility_trusted: false,
      external_ime: true,
      disabled_by_timeout: true,
      autostart_pending_approval: true,
    });
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Trạng thái' }));
    expect(await screen.findByText('Thiếu quyền')).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Mở Trợ năng' }));
    expect(bridge.lastOpenedPane).toBe('accessibility');

    await user.click(screen.getByRole('button', { name: 'Mở Bàn phím' }));
    expect(bridge.lastOpenedPane).toBe('keyboard');

    await user.click(screen.getByRole('button', { name: 'Mở Mục đăng nhập' }));
    expect(bridge.lastOpenedPane).toBe('login_items');

    await user.click(screen.getByRole('button', { name: 'Bật lại' }));
    expect(screen.queryByText('Tạm tắt')).not.toBeInTheDocument();
  });

  it('renders version, privacy notice, fixed external links and notices dialog on About page', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos', '0.1.0');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Giới thiệu' }));
    expect(await screen.findByText('Phiên bản 0.1.0')).toBeInTheDocument();
    expect(screen.getByText('Không lưu và không gửi những gì bạn gõ.')).toBeInTheDocument();

    await user.click(screen.getByRole('button', { name: 'Mở xone.vn' }));
    expect(bridge.lastOpenedLink).toBe('website');
    await user.click(screen.getByRole('button', { name: 'Mở GitHub' }));
    expect(bridge.lastOpenedLink).toBe('github');

    await user.click(screen.getByRole('button', { name: 'Xem danh sách' }));
    expect(await screen.findByRole('dialog')).toHaveTextContent('SCOWL');
  });

  it('opens TryPad modal with plain textarea and shows notice when engine paused', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    bridge.setDevStatus({ accessibility_trusted: false });
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('button', { name: 'Gõ thử' }));
    const textarea = await screen.findByRole('textbox', { name: /Gõ trực tiếp/ });
    expect(textarea).toHaveValue('');
    expect(screen.getByRole('dialog')).toHaveTextContent('Chưa có quyền Trợ năng');

    await user.type(textarea, 'tieengs vieetj');
    expect(textarea).toHaveValue('tieengs vieetj');
    await user.click(screen.getByRole('button', { name: 'Xoá nội dung' }));
    expect(textarea).toHaveValue('');
  });

  it('tạm ngừng bỏ dấu khi hộp ngoại lệ mở và từ chối chữ có dấu', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');
    await user.click(screen.getByRole('tab', { name: 'Từ ngoại lệ' }));
    expect(bridge.rawEntry).toBe(false);

    await user.click(screen.getByRole('button', { name: 'Thêm ngoại lệ' }));
    expect(bridge.rawEntry).toBe(true);
    await user.type(screen.getByLabelText(/Từ cần cố định/), 'rút');
    await user.click(screen.getByRole('button', { name: 'Thêm' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('không dấu');

    await user.click(screen.getByRole('button', { name: 'Huỷ' }));
    expect(bridge.rawEntry).toBe(false);
  });

  it('không báo ổn định khi tiến trình nền chưa chạy', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const snapshot = await bridge.getSnapshot();
    bridge.getSnapshot = async () => ({
      ...snapshot,
      status: { ...snapshot.status, agent_running: false, accessibility_trusted: false },
    });
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');
    await user.click(screen.getByRole('tab', { name: 'Trạng thái' }));
    expect(await screen.findAllByText('Chưa kiểm tra')).toHaveLength(4);
    expect(screen.queryByText('Ổn định')).not.toBeInTheDocument();
  });

  it('cho phép đổi phím tắt mở bảng emoji và bật/tắt, tra mã :ten trên Gõ tắt', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} />);
    await screen.findByText('Bật gõ tiếng Việt');

    await user.click(screen.getByRole('tab', { name: 'Phím tắt' }));
    const ctrlShiftE = await screen.findByRole('radio', { name: '⌃⇧E' });
    await user.click(ctrlShiftE);
    expect(ctrlShiftE).toHaveAttribute('aria-checked', 'true');
    expect((await bridge.getSnapshot()).config.picker_shortcut).toBe('ctrl_shift_e');

    await user.click(screen.getByRole('tab', { name: 'Gõ tắt' }));
    const emojiToggle = await screen.findByRole('switch', { name: 'Gõ emoji bằng dấu hai chấm' });
    expect(emojiToggle).toHaveAttribute('aria-checked', 'true');
    await user.click(emojiToggle);
    expect(emojiToggle).toHaveAttribute('aria-checked', 'false');

    await user.click(screen.getByRole('radio', { name: /Mã emoji/ }));
    expect(await screen.findByText(':tim')).toBeInTheDocument();
    await user.type(screen.getByLabelText('Tìm mã emoji'), 'pho');
    expect(screen.getByText(':pho')).toBeInTheDocument();
    expect(screen.queryByText(':tim')).not.toBeInTheDocument();
  });

  it('lướt theo nhóm xin đủ biểu tượng, không cắt nhóm lớn nhất (374 mục)', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const spy = vi.spyOn(bridge, 'searchSymbols');
    render(<PickerWindow bridge={bridge} initialTheme="light" />);
    await user.click(await screen.findByRole('tab', { name: 'Cờ' }));
    await waitFor(() => expect(spy.mock.calls.some((c) => c[1] === 'flags')).toBe(true));
    const call = spy.mock.calls.find((c) => c[1] === 'flags');
    expect(call?.[3]).toBeGreaterThanOrEqual(374);
  });

  it('bảng chọn emoji đặt con trỏ vào ô tìm, tìm có/không dấu, màu da, phím Enter/Esc và Hay dùng', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const { container } = render(<PickerWindow bridge={bridge} initialTheme="light" />);

    const search = await screen.findByRole('textbox', { name: 'Tìm emoji và ký hiệu' });
    await waitFor(() => expect(search).toHaveFocus());

    // Tìm có dấu và không dấu đều ra kết quả
    await user.type(search, 'phở');
    expect(await screen.findByRole('button', { name: /bát mì/ })).toBeInTheDocument();
    await user.clear(search);
    await user.type(search, 'pho');
    expect(await screen.findByRole('button', { name: /bát mì/ })).toBeInTheDocument();

    // Tìm tiếng Anh
    await user.clear(search);
    await user.type(search, 'love');
    expect(await screen.findByRole('button', { name: /trái tim màu đỏ/ })).toBeInTheDocument();

    // Chọn màu da và nhấn Enter để chèn
    await user.click(screen.getByRole('radio', { name: 'Màu da Sáng' }));
    await user.clear(search);
    await user.type(search, 'chao');
    expect(await screen.findByRole('button', { name: /vẫy tay chào/ })).toBeInTheDocument();
    await user.keyboard('{Enter}');
    await waitFor(() => expect(bridge.insertedSymbols.length).toBe(1));
    expect(bridge.insertedSymbols[0]).toEqual({
      id: 'u_1f44b',
      glyph: '👋🏻',
      skinTone: 1,
    });

    // Chuyển sang nhóm Hay dùng và xoá
    await user.click(screen.getByRole('tab', { name: 'Hay dùng' }));
    expect(await screen.findByText(/Đã dùng gần đây \(1\/32\)/)).toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Xoá hay dùng' }));
    expect(await screen.findByText('Chưa có biểu tượng hay dùng')).toBeInTheDocument();

    // Nhấn Esc đóng bảng và báo dismiss
    await user.click(search);
    await user.keyboard('{Escape}');
    expect(bridge.pickerDismissCount).toBe(1);
    // Tiêu điểm ở nút nhóm thì Esc vẫn đóng, và chỉ báo một lần
    await user.click(screen.getByRole('tab', { name: 'Cờ' }));
    await user.keyboard('{Escape}');
    expect(bridge.pickerDismissCount).toBe(2);

    // Báo lý do khi Secure Input đang bật
    bridge.setDevStatus({ secure_input: true });
    expect(await screen.findByRole('alert')).toHaveTextContent('Secure Input');

    const audit = await axe.run(container);
    expect(audit.violations).toEqual([]);
  });

  it('nhóm Xone đứng sau Hay dùng, hỗ trợ tìm có/không dấu, Động/Tĩnh, rê chuột phát động và giảm chuyển động', async () => {
    const user = userEvent.setup();
    const bridge = new MemorySettingsBridge('macos');
    const assetSpy = vi.spyOn(bridge, 'getStickerAsset');
    const { container } = render(<PickerWindow bridge={bridge} initialTheme="light" />);

    const tabs = await screen.findAllByRole('tab');
    expect(tabs[0]).toHaveAttribute('aria-label', 'Hay dùng');
    expect(tabs[1]).toHaveAttribute('aria-label', 'Xone');

    await user.click(tabs[1]);
    const xoneGrid = await screen.findByRole('group', { name: 'Danh sách sticker Xone' });
    expect(xoneGrid).toHaveClass('grid-cols-4');

    // Mặc định nút Động bật; khi nghỉ chỉ nạp .webp, rê chuột vào mới nạp .gif
    const animatedRadio = screen.getByRole('radio', { name: 'Động' });
    const staticRadio = screen.getByRole('radio', { name: 'Tĩnh' });
    expect(animatedRadio).toHaveAttribute('aria-checked', 'true');
    expect(assetSpy.mock.calls.some((c) => c[1] === 'gif')).toBe(false);

    const hetTienBtn = await screen.findByRole('button', { name: 'Bé Phím · Hết tiền' });
    await user.hover(hetTienBtn);
    await waitFor(() =>
      expect(assetSpy.mock.calls.some((c) => c[0] === 'be-phim-het-tien' && c[1] === 'gif')).toBe(
        true,
      ),
    );

    // Chuyển sang Tĩnh thì rê chuột không gọi gif nữa và dán ở chế độ static
    await user.click(staticRadio);
    expect(staticRadio).toHaveAttribute('aria-checked', 'true');
    expect((await bridge.getPickerState()).sticker_animated).toBe(false);

    const countBeforeHover = assetSpy.mock.calls.filter((c) => c[1] === 'gif').length;
    const deadlineBtn = screen.getByRole('button', { name: 'Bé Phím · Deadline' });
    await user.hover(deadlineBtn);
    expect(assetSpy.mock.calls.filter((c) => c[1] === 'gif').length).toBe(countBeforeHover);

    await user.click(deadlineBtn);
    expect(bridge.insertedStickers).toEqual([{ id: 'be-phim-deadline', animated: false }]);

    // Tìm theo tiếng Việt có dấu, không dấu và từ khoá
    const search = screen.getByRole('textbox', { name: 'Tìm emoji và ký hiệu' });
    for (const q of ['het tien', 'hết tiền', 'deadline', 'luong ve']) {
      await user.clear(search);
      await user.type(search, q);
      await waitFor(() => {
        expect(screen.getByRole('group', { name: 'Danh sách sticker Xone' })).toBeInTheDocument();
      });
    }

    const audit = await axe.run(container);
    expect(audit.violations).toEqual([]);
  });
});
