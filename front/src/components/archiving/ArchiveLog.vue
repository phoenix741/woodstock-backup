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

          <v-progress-linear v-if="loading" indeterminate></v-progress-linear>
          <v-alert v-else-if="missing" type="info" variant="tonal">
            This log no longer exists: it was deleted, or this run did not write any.
          </v-alert>
          <v-alert v-else-if="errorMessage" type="error" variant="tonal">{{ errorMessage }}</v-alert>
          <template v-else-if="log">
            <v-alert v-if="log.truncated" type="warning" variant="tonal" density="compact" class="mb-3">
              Only the end of this log is shown ({{ filesize(log.size) }} in total). Download it to read the rest.
            </v-alert>
            <pre v-if="log.content" class="archive-log">{{ log.content }}</pre>
            <div v-else class="text-medium-emphasis">
              {{ kind === LogKind.Errors ? 'No warning or error in this log.' : 'This log is empty.' }}
            </div>
          </template>
        </v-card-text>
        <v-card-actions>
          <v-btn v-if="log" variant="text" prepend-icon="mdi-download" :href="`${url}?download=true`">Download</v-btn>
          <v-spacer></v-spacer>
          <v-btn color="primary" rounded variant="flat" @click="dialog = false">Close</v-btn>
        </v-card-actions>
      </v-card>
    </v-dialog>
  </v-btn>
</template>

<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { useAuth } from '@/composables/useAuth';
import filesize from '@/utils/filesize';

const props = defineProps<{ jobId: string }>();

enum LogKind {
  Errors = 'archive.error.log',
  Full = 'archive.log',
}

const dialog = ref(false);
const kind = ref(LogKind.Errors);

const loading = ref(false);
const missing = ref(false);
const errorMessage = ref<string>();
const log = ref<{ content: string; truncated: boolean; size: number }>();

const url = computed(() => `/api/archive-jobs/${encodeURIComponent(props.jobId)}/log/${kind.value}`);

// Read again each time the dialog opens: the job may still be writing.
watch([dialog, url], async (_, __, onCleanup) => {
  log.value = undefined;
  if (!dialog.value) return;

  const controller = new AbortController();
  onCleanup(() => controller.abort());

  loading.value = true;
  missing.value = false;
  errorMessage.value = undefined;
  try {
    const response = await fetch(url.value, { credentials: 'include', signal: controller.signal });
    if (response.status === 401) {
      useAuth().redirectToLogin();
      return;
    }
    if (response.status === 404) {
      missing.value = true;
    } else if (response.status === 403) {
      errorMessage.value = 'Only an administrator can read this log.';
    } else if (!response.ok) {
      errorMessage.value = `Failed to read the log: HTTP ${response.status}`;
    } else {
      const content = await response.text();
      log.value = {
        content,
        truncated: response.headers.get('x-log-truncated') === 'true',
        size: Number(response.headers.get('x-log-size')),
      };
    }
  } catch (e) {
    if (controller.signal.aborted) return;
    errorMessage.value = e instanceof Error ? e.message : 'Failed to read the log';
  }
  if (!controller.signal.aborted) loading.value = false;
});
</script>

<style scoped>
.archive-log {
  font-size: 0.75rem;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
</style>
