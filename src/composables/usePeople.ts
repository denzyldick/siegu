import { ref, onMounted, onBeforeUnmount } from 'vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import { listen } from '@/services/invoke';
import type { Person, NameSuggestionReview, FaceNameSuggestion } from '@/types/person';
import {
  getPeople,
  getUnnamedFaces,
  countUnnamedFaces,
  getPersonFaces,
  indexFaces,
  getIndexingStatus,
  assignNameToFace,
  renamePerson,
  mergePeople,
  deleteFace,
  applyNameSuggestions,
  suggestNamesForUnnamedFaces,
} from '@/services/tauri';
import { getFaceImageSrc, normalizeIndexingCount } from '@/composables/useMediaUtils';

/** Unnamed groups carry a base64 face crop each. Paging keeps the initial
 *  payload small in libraries with thousands of unclustered faces. */
const UNNAMED_PAGE_SIZE = 60;

export function usePeople() {
  const people = ref<Person[]>([]);
  const unnamedFaces = ref<Person[]>([]);
  const unnamedTotal = ref(0);
  const unnamedLoading = ref(false);
  const indexingCount = ref(0);
  const unlistenProgress = ref<UnlistenFn | null>(null);

  // Cross-group name candidates, computed on the first face click instead of
  // on page load: comparing every unnamed group against every named person is
  // the expensive part of the suggestion scan. Cached until a name changes,
  // which is when the named centroids (and therefore the matches) move.
  let nameCandidates: FaceNameSuggestion[] | null = null;
  let nameCandidatesPromise: Promise<FaceNameSuggestion[]> | null = null;

  function getNameCandidates(): Promise<FaceNameSuggestion[]> {
    if (nameCandidates) return Promise.resolve(nameCandidates);
    if (!nameCandidatesPromise) {
      nameCandidatesPromise = suggestNamesForUnnamedFaces()
        .then((list) => {
          nameCandidates = list;
          return list;
        })
        .catch((e) => {
          console.error('Failed to suggest names:', e);
          return [];
        })
        .finally(() => {
          nameCandidatesPromise = null;
        });
    }
    return nameCandidatesPromise;
  }

  async function fetchData(): Promise<void> {
    try {
      people.value = await getPeople();
      unnamedTotal.value = await countUnnamedFaces().catch(() => 0);
      unnamedFaces.value = await getUnnamedFaces(0, UNNAMED_PAGE_SIZE);
      unnamedTotal.value = Math.max(unnamedTotal.value, unnamedFaces.value.length);
      // Fresh people/embeddings may have changed since the last suggestion
      // scan (indexing, merges), so don't serve stale candidates.
      nameCandidates = null;
    } catch (e) {
      console.error('Failed to fetch people data:', e);
    }
  }

  /** Append the next page of unnamed groups instead of fetching every crop at
   *  once. Deduplicates by id because naming a group between pages shifts the
   *  offset. */
  async function loadMoreUnnamedFaces(): Promise<void> {
    if (unnamedLoading.value || unnamedFaces.value.length >= unnamedTotal.value) return;
    unnamedLoading.value = true;
    try {
      const page = await getUnnamedFaces(unnamedFaces.value.length, UNNAMED_PAGE_SIZE);
      const seen = new Set(unnamedFaces.value.map((face) => face.id));
      const fresh = page.filter((face) => !seen.has(face.id));
      // Push in place instead of replacing the array so Vue only mounts the
      // new cards instead of re-rendering the whole grid.
      unnamedFaces.value.push(...fresh);
      if (fresh.length < UNNAMED_PAGE_SIZE) {
        unnamedTotal.value = unnamedFaces.value.length;
      }
    } catch (e) {
      console.error('Failed to load more unnamed faces:', e);
    } finally {
      unnamedLoading.value = false;
    }
  }

  async function startIndexing(): Promise<void> {
    try {
      await indexFaces();
    } catch (e) {
      console.error('Failed to start indexing:', e);
    }
  }

  async function saveName(
    faceId: number | string,
    name: string,
    groupId?: number | string | null,
  ): Promise<boolean> {
    try {
      const targetId = await assignNameToFace(faceId, name);
      // Naming one group moves the named centroids, so cached matches for the
      // other groups can change. Drop them and recompute on the next click.
      nameCandidates = null;
      // Update in place instead of full refetch: move the named group from
      // unnamedFaces to people so the grid doesn't remount/reload thumbnails.
      // `groupId` is the unnamed group's person id (the emitted `faceId` is a
      // face id, which never equals the group id). Fall back to the group's
      // representative face so callers that don't pass it still work.
      const faceIdStr = String(faceId);
      const groupIdStr = groupId == null ? null : String(groupId);
      const idx = unnamedFaces.value.findIndex(
        (f) =>
          (groupIdStr !== null && String(f.id) === groupIdStr) ||
          String(f.representative_face_id) === faceIdStr,
      );
      if (idx !== -1) {
        const group = unnamedFaces.value.splice(idx, 1)[0];
        unnamedTotal.value = Math.max(0, unnamedTotal.value - 1);
        const existing = people.value.find((p) => String(p.id) === String(targetId));
        if (existing) {
          // The name matched a person we already show: the backend merged the
          // anonymous group into them, so add its faces instead of appending a
          // duplicate row.
          if (String(existing.id) !== String(group.id)) {
            existing.face_count += group.face_count;
          }
        } else {
          people.value.push({ ...group, id: targetId as unknown as number, name });
        }
      }
      return true;
    } catch (e) {
      console.error('Failed to assign name:', e);
      return false;
    }
  }

  async function renamePersonById(id: number, newName: string): Promise<void> {
    try {
      await renamePerson(id, newName);
      const person = people.value.find((p) => p.id === id);
      if (person) person.name = newName;
    } catch (e) {
      console.error('Failed to rename person:', e);
    }
  }

  async function mergePersonById(fromId: number, toId: number): Promise<void> {
    try {
      await mergePeople(fromId, toId);
      await fetchData();
    } catch (e) {
      console.error('Failed to merge people:', e);
    }
  }

  async function fetchClusterFaces(personId: number) {
    try {
      return await getPersonFaces(personId);
    } catch (e) {
      console.error('Failed to fetch cluster faces:', e);
      return [];
    }
  }

  async function removeFace(faceId: number): Promise<boolean> {
    try {
      await deleteFace(faceId);
      return true;
    } catch (e) {
      console.error('Failed to remove face:', e);
      return false;
    }
  }

  async function suggestNames(
    threshold = 0.6,
    autoThreshold = 0.82,
  ): Promise<NameSuggestionReview> {
    try {
      return await applyNameSuggestions(threshold, autoThreshold);
    } catch (e) {
      console.error('Failed to suggest names:', e);
      return { applied: 0, suggestions: [] };
    }
  }

  function formatIndexingCount(value: number): string {
    return normalizeIndexingCount(value).toLocaleString(
      localStorage.getItem('siegu_language') || 'en',
    );
  }

  onMounted(async () => {
    await fetchData();
    const count = await getIndexingStatus();
    indexingCount.value = normalizeIndexingCount(count);

    unlistenProgress.value = await listen('indexing-progress', (event) => {
      indexingCount.value = normalizeIndexingCount(event.payload);
      if (indexingCount.value === 0) {
        fetchData();
      }
    });
  });

  onBeforeUnmount(() => {
    unlistenProgress.value?.();
  });

  return {
    people,
    unnamedFaces,
    unnamedTotal,
    unnamedLoading,
    loadMoreUnnamedFaces,
    indexingCount,
    fetchData,
    startIndexing,
    saveName,
    renamePersonById,
    mergePersonById,
    fetchClusterFaces,
    removeFace,
    suggestNames,
    getNameCandidates,
    formatIndexingCount,
    getFaceImageSrc,
  };
}
