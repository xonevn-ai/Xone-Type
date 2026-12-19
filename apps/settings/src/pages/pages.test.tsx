import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import axe from 'axe-core';
import { describe, expect, it } from 'vitest';
import { App } from '../App';
import { MemorySettingsBridge } from '../bridge/memoryBridge';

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

  it('hides unfinished pages from sidebar in production mode (showAllPages=false)', async () => {
    const bridge = new MemorySettingsBridge('macos');
    render(<App bridge={bridge} showAllPages={false} />);
    await screen.findByText('Bật gõ tiếng Việt');

    const tabs = screen.getAllByRole('tab').map((el) => el.textContent?.trim());
    expect(tabs).toEqual(['Chung', 'Gõ tắt']);
  });
});
