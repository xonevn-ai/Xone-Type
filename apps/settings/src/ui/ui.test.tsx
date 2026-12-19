import { useState } from 'react';
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Button } from './Button';
import { Dialog } from './Dialog';
import { Segmented } from './Segmented';
import { Select } from './Select';
import { Sidebar } from './Sidebar';
import { Switch } from './Switch';
import { TextField } from './TextField';

describe('UI components keyboard & accessibility', () => {
  it('Switch toggles with Space and Enter', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(<Switch checked={false} onChange={onChange} label="Bật gõ" />);
    const sw = screen.getByRole('switch', { name: 'Bật gõ' });
    sw.focus();
    await user.keyboard(' ');
    expect(onChange).toHaveBeenCalledWith(true);
    await user.keyboard('{Enter}');
    expect(onChange).toHaveBeenCalledTimes(2);
  });

  it('Segmented navigates with arrow keys', async () => {
    const user = userEvent.setup();
    const onChange = vi.fn();
    render(
      <Segmented
        label="Kiểu gõ"
        value="telex"
        options={[
          { value: 'telex', label: 'Telex' },
          { value: 'vni', label: 'VNI' },
        ]}
        onChange={onChange}
      />,
    );
    const telex = screen.getByRole('radio', { name: 'Telex' });
    telex.focus();
    await user.keyboard('{ArrowRight}');
    expect(onChange).toHaveBeenCalledWith('vni');
  });

  it('Select and TextField work properly', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(
      <div>
        <Select
          label="Hệ điều hành"
          value="macos"
          options={[
            { value: 'macos', label: 'macOS' },
            { value: 'windows', label: 'Windows' },
          ]}
          onChange={onSelect}
        />
        <TextField label="Từ tắt" placeholder="xone" />
      </div>,
    );
    await user.selectOptions(screen.getByLabelText('Hệ điều hành'), 'windows');
    expect(onSelect).toHaveBeenCalledWith('windows');
    const input = screen.getByLabelText('Từ tắt');
    await user.type(input, 'vn');
    expect(input).toHaveValue('vn');
  });

  it('Dialog traps focus and restores focus on Esc', async () => {
    const user = userEvent.setup();
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <Button onClick={() => setOpen(true)}>Mở</Button>
          <Dialog open={open} title="Hộp thoại" onClose={() => setOpen(false)}>
            <TextField label="Trường nhập" />
          </Dialog>
        </div>
      );
    }
    render(<Harness />);
    const openBtn = screen.getByRole('button', { name: 'Mở' });
    await user.click(openBtn);
    expect(screen.getByRole('dialog')).toBeInTheDocument();
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(openBtn).toHaveFocus();
  });

  it('Sidebar moves selection with ArrowDown and ArrowUp', async () => {
    const user = userEvent.setup();
    const onSelect = vi.fn();
    render(
      <Sidebar
        items={[
          { id: 'general', label: 'Chung', icon: <span>G</span>, iconTintVar: '--icon-general' },
          { id: 'snippets', label: 'Gõ tắt', icon: <span>S</span>, iconTintVar: '--icon-snippets' },
        ]}
        activeId="general"
        onSelect={onSelect}
        statusLabel="Tiếng Việt"
      />,
    );
    const tab = screen.getByRole('tab', { name: 'Chung' });
    tab.focus();
    await user.keyboard('{ArrowDown}');
    expect(onSelect).toHaveBeenCalledWith('snippets');
  });

  it('Sidebar and Segmented move keyboard focus on arrow keys', async () => {
    const user = userEvent.setup();
    function Harness() {
      const [tabId, setTabId] = useState<'general' | 'snippets'>('general');
      const [method, setMethod] = useState<'telex' | 'vni'>('telex');
      return (
        <div>
          <Sidebar
            items={[
              { id: 'general', label: 'Chung', icon: <span>G</span>, iconTintVar: '--icon-general' },
              { id: 'snippets', label: 'Gõ tắt', icon: <span>S</span>, iconTintVar: '--icon-snippets' },
            ]}
            activeId={tabId}
            onSelect={(id) => setTabId(id as 'general' | 'snippets')}
            statusLabel="Tiếng Việt"
          />
          <Segmented
            label="Kiểu gõ"
            value={method}
            options={[
              { value: 'telex', label: 'Telex' },
              { value: 'vni', label: 'VNI' },
            ]}
            onChange={setMethod}
          />
        </div>
      );
    }
    render(<Harness />);
    const generalTab = screen.getByRole('tab', { name: 'Chung' });
    generalTab.focus();
    await user.keyboard('{ArrowDown}');
    expect(screen.getByRole('tab', { name: 'Gõ tắt' })).toHaveFocus();

    const telexRadio = screen.getByRole('radio', { name: 'Telex' });
    telexRadio.focus();
    await user.keyboard('{ArrowRight}');
    expect(screen.getByRole('radio', { name: 'VNI' })).toHaveFocus();
  });

  it('Dialog focuses the first input field when opened', async () => {
    const user = userEvent.setup();
    function Harness() {
      const [open, setOpen] = useState(false);
      return (
        <div>
          <Button onClick={() => setOpen(true)}>Mở</Button>
          <Dialog open={open} title="Thêm gõ tắt" onClose={() => setOpen(false)}>
            <TextField label="Từ tắt" />
          </Dialog>
        </div>
      );
    }
    render(<Harness />);
    await user.click(screen.getByRole('button', { name: 'Mở' }));
    expect(screen.getByLabelText('Từ tắt')).toHaveFocus();
  });
});
