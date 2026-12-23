<template>
  <div class="archive-failure text-body-2">
    <div class="text-error">{{ failure.message }}</div>
    <ul class="archive-failure__groups">
      <li v-for="group in failure.skipped" :key="group.errorType">
        {{ archiveErrorTypeLabel(group.errorType) }} ({{ toNumber(group.count) }})
      </li>
    </ul>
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
</script>

<style scoped>
.archive-failure {
  overflow-wrap: anywhere;
}

.archive-failure__groups {
  margin: 0;
  padding-left: 20px;
}
</style>
