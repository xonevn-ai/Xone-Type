import { useState } from 'react';
import { ExternalLink } from 'lucide-react';
import type { ExternalLinkKey } from '../bridge/types';
import { Button } from '../ui/Button';
import { Dialog } from '../ui/Dialog';
import { Group } from '../ui/Group';
import { Row } from '../ui/Row';
import { XoneLogo } from '../ui/XoneLogo';

interface AboutPageProps {
  version: string;
  thirdPartyNotices: string;
  onOpenLink: (key: ExternalLinkKey) => Promise<void>;
}

export function AboutPage({ version, thirdPartyNotices, onOpenLink }: AboutPageProps) {
  const [noticesOpen, setNoticesOpen] = useState(false);

  return (
    <div className="flex flex-col gap-5">
      <Group>
        <div
          style={{ padding: 'var(--space-4)' }}
          className="settings-row flex items-center gap-4"
        >
          <XoneLogo size="lg" />
          <div className="min-w-0 flex-1">
            <div
              style={{ fontSize: 'var(--fs-lg)', color: 'var(--fg-primary)' }}
              className="font-semibold"
            >
              XONE Type
            </div>
            <div style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-secondary)' }}>
              Phiên bản {version}
            </div>
            <div
              style={{ fontSize: 'var(--fs-xs)', color: 'var(--fg-secondary)', marginTop: 4 }}
            >
              Không lưu và không gửi những gì bạn gõ.
            </div>
          </div>
        </div>
      </Group>

      <Group title="Thông tin & Mã nguồn">
        <Row
          title="Trang chủ"
          description="https://xone.vn"
          control={
            <Button onClick={() => void onOpenLink('website')}>
              <span>Mở xone.vn</span>
              <ExternalLink className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>
          }
        />
        <Row
          title="Mã nguồn mở"
          description="https://github.com/xonevn-ai/Xone-Type"
          control={
            <Button onClick={() => void onOpenLink('github')}>
              <span>Mở GitHub</span>
              <ExternalLink className="w-3.5 h-3.5" aria-hidden="true" />
            </Button>
          }
        />
        <Row
          title="Giấy phép"
          description="Phát hành theo giấy phép mã nguồn mở MIT"
          control={
            <span style={{ fontSize: 'var(--fs-sm)', color: 'var(--fg-secondary)' }}>MIT</span>
          }
        />
        <Row
          title="Giấy phép bên thứ ba"
          description="Thông báo bản quyền của SCOWL, Tatoeba và các thư viện sử dụng"
          control={<Button onClick={() => setNoticesOpen(true)}>Xem danh sách</Button>}
        />
      </Group>

      <Dialog
        open={noticesOpen}
        title="Giấy phép bên thứ ba"
        onClose={() => setNoticesOpen(false)}
        footer={
          <div className="flex justify-end">
            <Button variant="primary" onClick={() => setNoticesOpen(false)}>
              Đóng
            </Button>
          </div>
        }
      >
        <pre
          style={{
            fontFamily: 'var(--font-mono)',
            fontSize: 'var(--fs-xs)',
            color: 'var(--fg-primary)',
            backgroundColor: 'var(--bg-subtle)',
            border: '1px solid var(--border-subtle)',
            borderRadius: 'var(--control-radius)',
            padding: 'var(--space-3)',
          }}
          className="m-0 max-h-72 overflow-auto whitespace-pre-wrap break-words"
        >
          {thirdPartyNotices || 'Không có thông tin giấy phép bổ sung.'}
        </pre>
      </Dialog>
    </div>
  );
}
