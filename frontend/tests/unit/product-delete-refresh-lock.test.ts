import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const source = readFileSync(
  fileURLToPath(new URL('../../src/views/product/tabs/ProductListTab.vue', import.meta.url)),
  'utf8'
).replace(/\r\n/g, '\n');

const handler = (name: string) => {
  const start = source.indexOf(`const ${name} = async`);
  expect(start).toBeGreaterThanOrEqual(0);
  return source.slice(start, source.indexOf('\n};', start));
};

describe('product deletion refresh contract', () => {
  it.each([
    ['handleDelete', 'await deleteProduct(row.id);'],
    ['handleBatchDelete', 'await batchDeleteProducts(selectedIds.value);'],
  ])('%s reloads the server list and total before reporting success', (name, mutation) => {
    const body = handler(name);
    const deleted = body.indexOf(mutation);
    const refreshed = body.indexOf('await fetchData();');
    const succeeded = body.indexOf(
      "ElMessage.success(t('product.productListTab.messageDeleteSuccess'))"
    );
    expect(deleted).toBeGreaterThanOrEqual(0);
    expect(refreshed).toBeGreaterThan(deleted);
    expect(succeeded).toBeGreaterThan(refreshed);
    expect(body).not.toMatch(/products\.value\s*=|products\.value\.splice/);
  });

  it('updates the total statistic when the server total changes independently', () => {
    expect(source).toMatch(
      /watch\(\[products, total\], \(\) => \{\s*stats\.totalProducts = total\.value;/
    );
    expect(source).toContain(':total="total"');
  });
});
