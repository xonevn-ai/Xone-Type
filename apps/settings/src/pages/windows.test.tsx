import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { App } from '../App';
import { MemorySettingsBridge } from '../bridge/memoryBridge';

describe('Cài đặt trên Windows', () => {
  it('trang Phím tắt hiện Ctrl, Alt chứ không hiện ký hiệu phím Mac', async () => {
    const user = userEvent.setup();
    render(<App bridge={new MemorySettingsBridge('windows')} />);
    await user.click(await screen.findByRole('tab', { name: 'Phím tắt' }));
    expect(await screen.findByText('Ctrl+Shift')).toBeInTheDocument();
    expect(screen.getByText('Ctrl+Alt+E')).toBeInTheDocument();
    expect(screen.queryByText('⌃⇧')).not.toBeInTheDocument();
    expect(screen.queryByText('⌃⌥E')).not.toBeInTheDocument();
  });

  it('trang Trạng thái ẩn quyền Trợ năng và Secure Input', async () => {
    const user = userEvent.setup();
    render(<App bridge={new MemorySettingsBridge('windows')} />);
    await user.click(await screen.findByRole('tab', { name: 'Trạng thái' }));
    expect(await screen.findByText('Nguồn nhập bàn phím')).toBeInTheDocument();
    expect(screen.queryByText(/Quyền Trợ năng/)).not.toBeInTheDocument();
    expect(screen.queryByText(/Secure Input/)).not.toBeInTheDocument();
  });

  it('macOS vẫn giữ nguyên hai mục và ký hiệu phím', async () => {
    const user = userEvent.setup();
    render(<App bridge={new MemorySettingsBridge('macos')} />);
    await user.click(await screen.findByRole('tab', { name: 'Trạng thái' }));
    expect(await screen.findByText(/Quyền Trợ năng/)).toBeInTheDocument();
    expect(screen.getByText(/Secure Input/)).toBeInTheDocument();
  });
});
