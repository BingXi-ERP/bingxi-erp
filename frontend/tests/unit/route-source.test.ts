import { describe, expect, it } from 'vitest';
import { collectLegacyNavigationReferencesFromSource } from './route-source';

describe('退役路径导航扫描', () => {
  it('识别可选链导航调用', () => {
    const source = `<script setup>router?.push('/supplier')</script>`;

    expect(
      collectLegacyNavigationReferencesFromSource(source, 'src/views/retired-route-fixture.vue', [
        '/supplier',
      ])
    ).toEqual([
      expect.objectContaining({
        file: 'src/views/retired-route-fixture.vue',
        line: 1,
        target: '/supplier',
        retiredFrom: '/supplier',
      }),
    ]);
  });
});
