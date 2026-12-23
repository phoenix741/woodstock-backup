<template>
  <v-card variant="tonal" rounded="lg" style="max-width: 480px">
    <v-table density="compact" class="bg-transparent">
      <tbody>
        <tr>
          <td>Profile</td>
          <td class="text-right">{{ information.profileName }}</td>
        </tr>
        <tr>
          <td>Hosts</td>
          <td class="text-right">{{ information.hostsDone }} / {{ information.hostsTotal }}</td>
        </tr>
        <tr v-if="information.hostFailures.length">
          <td>Failed hosts</td>
          <td class="text-right">
            <v-tooltip location="bottom">
              <template #activator="{ props: tooltipProps }">
                <span v-bind="tooltipProps">{{ toNumber(information.hostFailures.length) }}</span>
              </template>
              <div v-for="failure in information.hostFailures" :key="failure.hostname">{{ failure.hostname }}</div>
            </v-tooltip>
          </td>
        </tr>
        <tr>
          <td>File count</td>
          <td class="text-right">{{ toNumber(information.fileCount) }}</td>
        </tr>
        <tr>
          <td>Archive size</td>
          <td class="text-right">{{ filesize(information.archiveSize) }}</td>
        </tr>
        <tr v-if="information.cancelled">
          <td>Cancelled</td>
          <td class="text-right">Yes</td>
        </tr>
      </tbody>
    </v-table>
  </v-card>

  <v-card
    v-for="failure in explainedFailures"
    :key="failure.hostname"
    variant="tonal"
    rounded="lg"
    style="max-width: 720px"
  >
    <v-card-text>
      <div class="text-body-1 font-weight-medium">{{ failure.hostname }}</div>
      <ArchiveHostFailure :failure="failure" />
    </v-card-text>
  </v-card>

  <div v-if="information.jobId">
    <ArchiveLog :job-id="information.jobId" />
  </div>
</template>

<script setup lang="ts">
import { computed } from 'vue';
import type { FragmentType } from '@/generated';
import { useFragment } from '@/generated';
import filesize from '@/utils/filesize';
import { toNumber } from '../hosts/hosts.utils';
import ArchiveHostFailure from '../archiving/ArchiveHostFailure.vue';
import ArchiveLog from '../archiving/ArchiveLog.vue';
import { ArchiveHostFailureFragment } from '../archiving/archiveFailure.fragment';
import { EventArchiveInformationFragment } from './events.fragment';

const props = defineProps<{ information: FragmentType<typeof EventArchiveInformationFragment> }>();

const information = computed(() => useFragment(EventArchiveInformationFragment, props.information));
// The older events only name the failed hosts: nothing more to show than the row above.
const explainedFailures = computed(() =>
  information.value.hostFailures.filter((failure) => useFragment(ArchiveHostFailureFragment, failure).message !== ''),
);
</script>
