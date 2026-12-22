<template>
  <div class="archive-failure text-body-2">
    <div class="text-error">{{ failure.message }}</div>
    <div v-for="group in failure.skipped" :key="group.errorType" class="mt-2">
      <div class="font-weight-medium">{{ archiveErrorTypeLabel(group.errorType) }} ({{ toNumber(group.count) }})</div>
      <ul class="archive-failure__examples text-caption text-medium-emphasis">
        <li v-for="(example, index) in group.examples" :key="index">
          <span class="archive-failure__path">{{ example.path }}</span>
          <template v-if="example.message"> — {{ example.message }}</template>
        </li>
        <li v-if="hiddenCount(group) > 0">and {{ toNumber(hiddenCount(group)) }} more</li>
      </ul>
    </div>
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import { useFragment, type FragmentType } from '@/generated';
import { toNumber } from '@/components/hosts/hosts.utils';
import { ArchiveHostFailureFragment } from './archiveFailure.fragment';
import { archiveErrorTypeLabel } from './archiveFailure.labels';

const props = defineProps<{ failure: FragmentType<typeof ArchiveHostFailureFragment> }>();

const failure = computed(() => useFragment(ArchiveHostFailureFragment, props.failure));

function hiddenCount(group: { count: bigint; examples: unknown[] }): number {
  return Number(group.count) - group.examples.length;
}
</script>

<style scoped>
.archive-failure {
  overflow-wrap: anywhere;
}

.archive-failure__examples {
  margin: 0;
  padding-left: 20px;
}

.archive-failure__path {
  font-family: monospace;
}
</style>
