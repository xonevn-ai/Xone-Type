import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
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
});
