<template>
  <v-btn size="small" variant="tonal" prepend-icon="mdi-text-box-outline">
    View log
    <v-dialog v-model="dialog" activator="parent" max-width="1100" scrollable>
      <v-card title="Archive log">
        <v-card-text>
          <v-btn-toggle v-model="kind" mandatory density="compact" variant="outlined" class="mb-3">
            <v-btn :value="LogKind.Errors">Errors</v-btn>
            <v-btn :value="LogKind.Full">Full log</v-btn>
          </v-btn-toggle>
          <!-- Created again each time the dialog opens: the job may still be writing. -->
          <LogComponent v-if="dialog" :key="url" :url="url"></LogComponent>
          <a :href="url" target="_blank">Show in a new tab</a>
        </v-card-text>
        <v-card-actions>
          <v-btn variant="text" prepend-icon="mdi-download" :href="`${url}?download=true`">Download</v-btn>
          <v-spacer></v-spacer>
          <v-btn color="primary" rounded variant="flat" @click="dialog = false">Close</v-btn>
        </v-card-actions>
      </v-card>
    </v-dialog>
  </v-btn>
</template>

<script setup lang="ts">
import { computed, ref } from 'vue';
import LogComponent from '@/components/backups/LogComponent.vue';

const props = defineProps<{ jobId: string }>();

enum LogKind {
  Errors = 'archive.error.log',
  Full = 'archive.log',
}

const dialog = ref(false);
const kind = ref(LogKind.Errors);

const url = computed(() => `/api/archive-jobs/${encodeURIComponent(props.jobId)}/log/${kind.value}`);
</script>
