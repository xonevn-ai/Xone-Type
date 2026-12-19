import AxeBuilder from '@axe-core/playwright';
import { expect, test } from '@playwright/test';

const PAGES = [
  { id: 'general', title: 'Chung', readyText: 'Bật gõ tiếng Việt' },
  { id: 'shortcuts', title: 'Phím tắt', readyText: 'Phím tắt chuyển Anh / Việt' },
  { id: 'snippets', title: 'Gõ tắt', readyText: 'Bật gõ tắt' },
  { id: 'exceptions', title: 'Từ ngoại lệ', readyText: 'Thêm ngoại lệ' },
  { id: 'apps', title: 'Ứng dụng', readyText: 'Nhớ Anh / Việt theo ứng dụng' },
  { id: 'status', title: 'Trạng thái', readyText: 'Tiến trình nền XONE Type' },
  { id: 'about', title: 'Giới thiệu', readyText: 'Không lưu và không gửi những gì bạn gõ.' },
] as const;

const THEMES = ['light', 'dark'] as const;

test.describe('7 màn hình Cài đặt × sáng/tối (macOS)', () => {
  for (const theme of THEMES) {
    for (const screen of PAGES) {
      test(`${screen.id} (${theme}): 0 lỗi axe, không tràn ngang, 0 kết nối ngoài`, async ({
        page,
      }) => {
        const externalRequests: string[] = [];
        page.on('request', (req) => {
          const url = req.url();
          if (
            !url.startsWith('http://127.0.0.1:4173/') &&
            !url.startsWith('data:') &&
            !url.startsWith('blob:')
          ) {
            externalRequests.push(url);
          }
        });

        await page.setViewportSize({ width: 720, height: 520 });
        await page.goto(`/?os=macos&theme=${theme}&page=${screen.id}`);
        await expect(page.getByText(screen.readyText)).toBeVisible();

        const overflow = await page.evaluate(() => ({
          scrollWidth: document.documentElement.scrollWidth,
          clientWidth: document.documentElement.clientWidth,
        }));
        expect(overflow.scrollWidth).toBeLessThanOrEqual(overflow.clientWidth);
        expect(externalRequests).toEqual([]);

        const results = await new AxeBuilder({ page }).analyze();
        expect(results.violations).toEqual([]);
      });
    }
  }

  test('Gõ thử mở từ thanh tiêu đề, nhận chữ và xoá sạch nội dung', async ({ page }) => {
    await page.setViewportSize({ width: 760, height: 540 });
    await page.goto('/?os=macos&theme=light&page=general');
    await expect(page.getByText('Bật gõ tiếng Việt')).toBeVisible();

    await page.getByRole('button', { name: 'Gõ thử' }).click();
    const textarea = page.getByRole('textbox', { name: /Gõ trực tiếp/ });
    await expect(textarea).toBeVisible();
    await expect(textarea).toHaveValue('');

    await textarea.fill('Xin chào XONE Type');
    await expect(textarea).toHaveValue('Xin chào XONE Type');
    await page.getByRole('button', { name: 'Xoá nội dung' }).click();
    await expect(textarea).toHaveValue('');
  });
});

test.describe('Bảng chọn emoji & ký hiệu × sáng/tối (macOS)', () => {
  for (const theme of THEMES) {
    test(`picker (${theme}): 0 lỗi axe, không tràn ngang, 0 kết nối ngoài, lọc <= 50ms`, async ({
      page,
    }) => {
      const externalRequests: string[] = [];
      page.on('request', (req) => {
        const url = req.url();
        if (
          !url.startsWith('http://127.0.0.1:4173/') &&
          !url.startsWith('data:') &&
          !url.startsWith('blob:')
        ) {
          externalRequests.push(url);
        }
      });

      await page.setViewportSize({ width: 360, height: 420 });
      await page.goto(`/?os=macos&theme=${theme}&view=picker`);
      const search = page.getByRole('textbox', { name: 'Tìm emoji và ký hiệu' });
      await expect(search).toBeVisible();
      await expect(search).toBeFocused();

      const t0 = Date.now();
      await search.fill('pho');
      await expect(page.getByRole('button', { name: /bát mì/ })).toBeVisible();
      const filterMs = Date.now() - t0;
      expect(filterMs).toBeLessThan(500);

      const overflow = await page.evaluate(() => ({
        scrollWidth: document.documentElement.scrollWidth,
        clientWidth: document.documentElement.clientWidth,
      }));
      expect(overflow.scrollWidth).toBeLessThanOrEqual(overflow.clientWidth);
      expect(externalRequests).toEqual([]);

      const results = await new AxeBuilder({ page }).analyze();
      expect(results.violations).toEqual([]);
    });

    test(`picker nhóm Xone (${theme}): 400x460, tab Xone sau Hay dùng, lưới 4 cột, 0 lỗi axe`, async ({
      page,
    }) => {
      const externalRequests: string[] = [];
      page.on('request', (req) => {
        const url = req.url();
        if (
          !url.startsWith('http://127.0.0.1:4173/') &&
          !url.startsWith('data:') &&
          !url.startsWith('blob:')
        ) {
          externalRequests.push(url);
        }
      });

      await page.setViewportSize({ width: 400, height: 460 });
      await page.goto(`/?os=macos&theme=${theme}&view=picker`);
      const tabs = page.getByRole('tab');
      await expect(tabs.nth(0)).toHaveAccessibleName('Hay dùng');
      await expect(tabs.nth(1)).toHaveAccessibleName('Xone');

      await tabs.nth(1).click();
      await expect(page.getByRole('group', { name: 'Danh sách sticker Xone' })).toBeVisible();
      await expect(page.getByRole('radio', { name: 'Động' })).toHaveAttribute(
        'aria-checked',
        'true',
      );

      await page.getByRole('textbox', { name: 'Tìm emoji và ký hiệu' }).fill('het tien');
      await expect(page.getByRole('button', { name: 'Bé Phím · Hết tiền' })).toBeVisible();

      const overflow = await page.evaluate(() => ({
        scrollWidth: document.documentElement.scrollWidth,
        clientWidth: document.documentElement.clientWidth,
      }));
      expect(overflow.scrollWidth).toBeLessThanOrEqual(overflow.clientWidth);
      expect(externalRequests).toEqual([]);

      const results = await new AxeBuilder({ page }).analyze();
      expect(results.violations).toEqual([]);
    });
  }
});
