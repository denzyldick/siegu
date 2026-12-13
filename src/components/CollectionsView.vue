<template>
  <div class="albums-container">
    <v-fade-transition>
      <div v-if="isManualAlbum && selectedIds.length > 0" class="bulk-toolbar-container">
        <v-sheet
          class="bulk-toolbar d-flex align-center px-6 py-3 rounded-pill elevation-3"
          color="rgb(var(--v-theme-primary))"
        >
          <v-btn
            icon="mdi-close"
            variant="text"
            density="comfortable"
            color="rgb(var(--v-theme-on-primary))"
            @click="clearSelection"
          ></v-btn>
          <div class="ml-4">
            <div
              class="text-subtitle-2 font-weight-bold"
              style="color: rgb(var(--v-theme-on-primary))"
            >
              {{ $t('albums.selected', { count: selectedIds.length }) }}
            </div>
          </div>
          <v-spacer></v-spacer>
          <v-btn
            variant="flat"
            color="rgb(var(--v-theme-surface))"
            class="px-3 px-sm-6 rounded-xl text-none font-weight-bold"
            size="small"
            :aria-label="$t('albums.remove_from_album')"
            @click="bulkRemoveFromAlbum"
          >
            <v-icon size="16">mdi-minus-circle-outline</v-icon>
            <span class="d-none d-sm-inline ml-2">{{ $t('albums.remove_from_album') }}</span>
          </v-btn>
        </v-sheet>
      </div>
    </v-fade-transition>

    <template v-if="!currentSectionItem && !trashView && !isSectionOverview">
      <div class="d-flex align-center px-2 mb-4">
        <div>
          <h1 class="text-h5 font-weight-bold text-high-emphasis letter-spacing-tight">
            {{ $t('albums.title') }}
          </h1>
          <p class="text-caption text-disabled">{{ $t('albums.desc') }}</p>
        </div>
        <v-spacer></v-spacer>
        <v-btn
          variant="flat"
          color="primary"
          class="new-album-btn px-3 px-sm-6"
          :aria-label="$t('albums.new_album')"
          @click="openNewAlbumDialog"
        >
          <v-icon size="18">mdi-plus</v-icon>
          <span class="d-none d-sm-inline ml-2">{{ $t('albums.new_album') }}</span>
        </v-btn>
      </div>

      <div
        v-if="albumsStore.sectionsError && !hasAnyItems"
        class="d-flex flex-column align-center justify-center py-12 ga-3 text-center"
      >
        <v-icon size="44" color="warning">mdi-alert-circle-outline</v-icon>
        <div class="text-body-1">{{ $t('common.something_went_wrong') }}</div>
        <div class="text-caption text-medium-emphasis">
          {{ $t('common.error_retry_hint') }}
        </div>
        <v-btn variant="tonal" color="primary" @click="albumsStore.loadSections()">
          {{ $t('common.retry') }}
        </v-btn>
      </div>
      <PageLoading v-else-if="!hasAnyItems && albumsStore.sectionsLoading" class="py-12" />
      <template v-else-if="hasAnyItems">
        <div class="collections-grid mb-6">
          <div
            v-for="section in gridSections"
            :key="section.id"
            class="collection-tile"
            role="button"
            tabindex="0"
            :aria-label="`${sectionTitle(section.id)} — ${sectionSubtitle(section)}`"
            @click="onSectionTileClick(section)"
            @keydown.enter.prevent="onSectionTileClick(section)"
            @keydown.space.prevent="onSectionTileClick(section)"
          >
            <div class="tile-preview">
              <template v-if="section.items.length >= 4">
                <div class="tile-mosaic">
                  <template v-for="(mosaicItem, i) in section.items.slice(0, 4)" :key="i">
                    <img :src="tileSrcVal(mosaicItem)" :alt="mosaicItem.name" class="mosaic-img" />
                    <div
                      v-if="!tileSrcVal(mosaicItem)"
                      class="mosaic-placeholder d-flex align-center justify-center"
                    >
                      <v-icon size="24" color="rgba(var(--v-theme-on-surface), 0.25)">{{
                        tileIcon(section.id)
                      }}</v-icon>
                    </div>
                  </template>
                </div>
              </template>
              <template v-else-if="section.items.length > 0">
                <img
                  :src="tileSrcVal(section.items[0])"
                  :alt="section.items[0].name"
                  class="tile-cover-img"
                />
                <div
                  v-if="!tileSrcVal(section.items[0])"
                  class="tile-cover-placeholder d-flex align-center justify-center"
                >
                  <v-icon size="44" color="rgba(var(--v-theme-on-surface), 0.25)">{{
                    tileIcon(section.id)
                  }}</v-icon>
                </div>
              </template>
              <div v-else class="tile-cover-placeholder d-flex align-center justify-center">
                <v-icon size="44" color="rgba(var(--v-theme-on-surface), 0.25)">{{
                  tileIcon(section.id)
                }}</v-icon>
              </div>
              <div class="tile-scrim"></div>
              <span class="tile-icon" aria-hidden="true">
                <v-icon size="16">{{ tileIcon(section.id) }}</v-icon>
              </span>
            </div>
            <div class="tile-label">
              <span class="tile-title text-subtitle-2 font-weight-bold text-high-emphasis">{{
                sectionTitle(section.id)
              }}</span>
              <span class="tile-subtitle text-caption text-medium-emphasis">{{
                sectionSubtitle(section)
              }}</span>
              <v-icon class="tile-chevron" size="18">mdi-chevron-right</v-icon>
            </div>
          </div>
        </div>

        <div v-if="showPeopleManageFallback" class="mb-8">
          <PeopleManagePanel
            :faces="unnamedFaces"
            :total="unnamedTotal"
            :loading="unnamedLoading"
            :indexing-count="indexingCount"
            @start-indexing="startPeopleIndexing"
            @view-cluster="handleViewCluster"
            @prompt-name="promptName"
            @suggest-names="fetchSuggestions"
            @load-more="loadMoreUnnamedFaces"
          />
        </div>
      </template>

      <div
        v-else
        class="empty-state-container d-flex flex-column align-center justify-center text-center"
      >
        <div
          class="create-album-card"
          role="button"
          tabindex="0"
          :aria-label="$t('albums.new_album')"
          @click="openNewAlbumDialog"
          @keydown.enter.prevent="openNewAlbumDialog"
          @keydown.space.prevent="openNewAlbumDialog"
        >
          <div class="create-album-icon mb-4">
            <v-icon size="28" color="rgb(var(--v-theme-primary))">mdi-plus</v-icon>
          </div>
          <h3 class="text-h6 font-weight-bold text-high-emphasis mb-1">
            {{ $t('albums.no_albums') }}
          </h3>
          <p class="text-body-2 text-medium-emphasis mb-5">{{ $t('albums.no_albums_hint') }}</p>
          <div class="benefit-list text-left">
            <div v-for="benefit in albumBenefits" :key="benefit.icon" class="benefit-item">
              <v-icon size="18" color="primary">{{ benefit.icon }}</v-icon>
              <span class="text-body-2 text-medium-emphasis">{{ benefit.text }}</span>
            </div>
          </div>
        </div>
      </div>
    </template>

    <template v-else-if="isSectionOverview && !currentSectionItem && !trashView">
      <div class="section-header d-flex align-center px-2 mb-5">
        <v-btn
          icon
          variant="text"
          size="small"
          class="section-back-btn"
          :aria-label="$t('albums.back')"
          @click="closeSection"
        >
          <v-icon size="20">mdi-arrow-left</v-icon>
        </v-btn>
        <div class="ml-3">
          <h1 class="text-h5 font-weight-bold text-high-emphasis letter-spacing-tight">
            {{ sectionTitle(openedSection!.id) }}
          </h1>
          <p class="text-body-2 text-medium-emphasis mb-0">
            {{ sectionSubtitle(openedSection!) }}
          </p>
        </div>
      </div>

      <h2
        v-if="openedSection!.id === 'people' && openedSection!.items.length > 0"
        class="overview-heading px-2"
      >
        {{ $t('people.your_people') }}
        <span class="overview-heading-count">{{ openedSection!.items.length }}</span>
      </h2>

      <div class="overview-grid mb-8">
        <div
          v-for="item in openedSection!.items"
          :key="item.id"
          class="collection-tile overview-tile"
          role="button"
          tabindex="0"
          :aria-label="`${item.name} — ${overviewItemCount(item)}`"
          @click="openItemFromSection(item)"
          @keydown.enter.prevent="openItemFromSection(item)"
          @keydown.space.prevent="openItemFromSection(item)"
        >
          <div class="overview-cover">
            <img :src="tileSrcVal(item)" :alt="item.name" class="tile-cover-img" />
            <div
              v-if="!tileSrcVal(item)"
              class="tile-cover-placeholder d-flex align-center justify-center"
            >
              <v-icon size="40" color="rgba(var(--v-theme-on-surface), 0.25)">{{
                itemIcon(item)
              }}</v-icon>
            </div>
            <div class="overview-scrim"></div>
            <span
              v-if="item.album?.share_count"
              class="overview-share text-caption d-flex align-center ga-1"
            >
              <v-icon size="12">mdi-eye-outline</v-icon>
              {{ item.album.share_count }}
            </span>
            <div class="overview-meta">
              <span class="overview-name">{{ item.name }}</span>
              <span class="overview-count">{{ overviewItemCount(item) }}</span>
            </div>
          </div>
        </div>
      </div>

      <div v-if="openedSection!.id === 'people'" class="mb-8">
        <PeopleManagePanel
          :faces="unnamedFaces"
          :total="unnamedTotal"
          :loading="unnamedLoading"
          :indexing-count="indexingCount"
          @start-indexing="startPeopleIndexing"
          @view-cluster="handleViewCluster"
          @prompt-name="promptName"
          @suggest-names="fetchSuggestions"
          @load-more="loadMoreUnnamedFaces"
        />
      </div>
    </template>

    <CollectionsTrash v-if="trashView" :columns="columns" @close="trashView = false" />

    <template v-if="currentSectionItem && !trashView">
      <div class="d-flex align-center px-2 mb-2">
        <v-btn icon variant="text" size="small" :aria-label="$t('albums.back')" @click="closeAlbum">
          <v-icon size="20">mdi-arrow-left</v-icon>
        </v-btn>
        <div class="ml-2">
          <h1 class="text-h6 font-weight-bold text-high-emphasis letter-spacing-tight">
            {{ currentSectionItem?.name }}
          </h1>
          <p class="text-caption text-disabled">
            <template v-if="currentSectionItem">
              {{ kindLabel(currentSectionItem.kind) }}
              <span class="mx-1">·</span>
            </template>
            {{ $t('albums.items_count', { count: currentSectionItem?.count ?? items.length }) }}
            <template v-if="isTrip && tripDateRange">
              <span class="mx-1">·</span>
              {{ tripDateRange }}
            </template>
          </p>

          <!-- Person multi-filter chips: include / exclude co-occurring people -->
          <div
            v-if="currentSectionItem?.kind === 'person'"
            class="person-filter-bar d-flex align-center flex-wrap ga-2 mt-2"
          >
            <v-tooltip
              v-for="pid in personFilterInclude"
              :key="'inc-' + pid"
              :text="personName(pid) || ''"
              :disabled="!personName(pid)"
              location="top"
            >
              <template #activator="{ props }">
                <button
                  v-bind="props"
                  type="button"
                  class="person-face-btn is-include"
                  :aria-label="personName(pid) || 'Remove filter'"
                  @click="togglePersonInclude(pid)"
                >
                  <img :src="personFaceSrc(pid)" class="person-face-img" alt="" />
                  <span class="person-face-badge">
                    <v-icon size="13">mdi-close</v-icon>
                  </span>
                </button>
              </template>
            </v-tooltip>
            <v-tooltip
              v-for="pid in personFilterExclude"
              :key="'exc-' + pid"
              :text="personName(pid) || ''"
              :disabled="!personName(pid)"
              location="top"
            >
              <template #activator="{ props }">
                <button
                  v-bind="props"
                  type="button"
                  class="person-face-btn is-exclude"
                  :aria-label="personName(pid) || 'Remove filter'"
                  @click="togglePersonExclude(pid)"
                >
                  <img :src="personFaceSrc(pid)" class="person-face-img" alt="" />
                  <span class="person-face-badge">
                    <v-icon size="13">mdi-close</v-icon>
                  </span>
                </button>
              </template>
            </v-tooltip>
            <v-btn-toggle
              v-if="personCooccurrences.length > 0"
              :model-value="personFilterMatch"
              @update:model-value="setPersonMatch"
              variant="outlined"
              density="compact"
              divided
              class="ml-2"
            >
              <v-btn size="small" value="and">{{ $t('search.person_match_and') }}</v-btn>
              <v-btn size="small" value="or">{{ $t('search.person_match_or') }}</v-btn>
            </v-btn-toggle>
            <v-btn
              v-if="isPersonFilterActive()"
              variant="text"
              size="small"
              color="error"
              @click="clearPersonFilters"
            >
              {{ $t('albums.clear_filters') }}
            </v-btn>
            <v-spacer />
            <v-progress-circular
              v-if="personFilterLoading"
              indeterminate
              size="18"
              width="2"
              class="ml-2"
            />
          </div>

          <!-- Co-occurrence suggestion chips: add people who appear in the same photos -->
          <div
            v-if="
              currentSectionItem?.kind === 'person' &&
              !isPersonFilterActive() &&
              personCooccurrences.length > 0 &&
              !personFilterLoading
            "
            class="person-cooccur-bar d-flex align-center flex-wrap ga-2 mt-2"
          >
            <span class="text-caption text-disabled">
              {{ $t('albums.also_with') }}
            </span>
            <v-tooltip
              v-for="co in personCooccurrences.slice(0, 8)"
              :key="co.person_id"
              :text="co.person_name || ''"
              :disabled="!co.person_name"
              location="top"
            >
              <template #activator="{ props }">
                <button
                  v-bind="props"
                  type="button"
                  class="person-face-btn"
                  :aria-label="co.person_name || 'Add person filter'"
                  @click="togglePersonInclude(co.person_id)"
                >
                  <img
                    :src="getFaceImageSrc(co.representative_crop, co.representative_encoded)"
                    class="person-face-img"
                    alt=""
                  />
                </button>
              </template>
            </v-tooltip>
          </div>
        </div>
        <v-spacer></v-spacer>
        <v-btn
          v-if="isTrip"
          icon
          variant="text"
          size="small"
          :aria-label="$t('albums.view_map')"
          @click="openTripMap"
        >
          <v-icon size="20">mdi-map-outline</v-icon>
        </v-btn>
        <v-menu v-if="currentSectionItem?.album || currentSectionItem?.kind === 'person'">
          <template v-slot:activator="{ props: menuProps }">
            <v-btn v-bind="menuProps" icon variant="text" size="small">
              <v-icon size="20">mdi-dots-vertical</v-icon>
            </v-btn>
          </template>
          <v-list density="compact">
            <v-list-item
              v-if="currentSectionItem?.kind === 'person'"
              @click="openManagePerson"
              prepend-icon="mdi-account-cog-outline"
            >
              <v-list-item-title>{{ $t('people.profile_actions') }}</v-list-item-title>
            </v-list-item>
            <v-list-item
              v-if="currentSectionItem?.kind === 'person'"
              @click="openSharePerson"
              prepend-icon="mdi-share-variant-outline"
            >
              <v-list-item-title>{{ $t('people.share_person') }}</v-list-item-title>
            </v-list-item>
            <template v-if="currentSectionItem?.album">
              <v-list-item
                v-if="currentSectionItem?.album?.kind === 'smart'"
                @click="editSmartAlbumRules"
                prepend-icon="mdi-tune-variant"
              >
                <v-list-item-title>{{ $t('albums.edit_rules') }}</v-list-item-title>
              </v-list-item>
              <v-list-item
                v-if="
                  ['manual', 'smart', 'trip'].includes(currentSectionItem?.album?.kind as string)
                "
                @click="shareAlbum"
                prepend-icon="mdi-share-variant-outline"
              >
                <v-list-item-title>{{ $t('albums.share_album') }}</v-list-item-title>
              </v-list-item>
              <v-list-item @click="openRenameDialog" prepend-icon="mdi-pencil-outline">
                <v-list-item-title>{{ $t('albums.rename_album') }}</v-list-item-title>
              </v-list-item>
              <v-list-item
                @click="confirmDelete = true"
                prepend-icon="mdi-delete-outline"
                color="error"
              >
                <v-list-item-title>{{ $t('albums.delete_album') }}</v-list-item-title>
              </v-list-item>
            </template>
          </v-list>
        </v-menu>
      </div>

      <div v-if="isManualAlbum" class="px-2 mb-3" style="max-width: 480px">
        <v-text-field
          v-model="query"
          :label="$t('albums.search_in_album')"
          variant="outlined"
          density="comfortable"
          hide-details
          clearable
          prepend-inner-icon="mdi-magnify"
        ></v-text-field>
      </div>

      <div
        v-if="isManualAlbum && !searching && items.length > 0"
        class="text-caption text-disabled px-2 mb-2"
      >
        {{ $t('albums.reorder_hint') }}
      </div>

      <div v-if="displayItems.length > 0 && useVirtualScroller">
        <DynamicScroller
          class="animate-fade-in"
          :items="virtualItems"
          :min-item-size="240"
          key-field="key"
          page-mode
          v-slot="{ item, active }"
        >
          <DynamicScrollerItem :item="item" :active="active">
            <div
              class="photo-row"
              :style="{ gridTemplateColumns: `repeat(${columns}, 1fr)` }"
              @dragover.prevent
              @drop="onDrop"
            >
              <div
                v-for="(photo, i) in item.photos"
                :key="photo.id"
                class="drag-item"
                :class="{ 'drag-over': dragIndex === item.startIndex + i }"
                :draggable="isManualAlbum && !selectionActive"
                @dragstart="onDragStart(photo, item.startIndex + i)"
                @dragover.prevent="onDragOver(item.startIndex + i)"
                @dragend="onDragEnd"
              >
                <MediaCard
                  :path="photo"
                  :selected="selectedIds.includes(photo.id)"
                  :selection-mode="selectedIds.length > 0"
                  @click="openViewer(item.startIndex + i)"
                  @select="toggleSelection"
                  @toggle-favorite="handleToggleFavorite"
                />
              </div>
            </div>
          </DynamicScrollerItem>
        </DynamicScroller>
        <div ref="prefetchSentinel" style="height: 1px"></div>
      </div>

      <div
        v-else
        class="photo-row"
        :style="{ gridTemplateColumns: `repeat(${columns}, 1fr)` }"
        @dragover.prevent
        @drop="onDrop"
      >
        <div
          v-for="(photo, index) in displayItems"
          :key="photo.id"
          class="drag-item"
          :class="{ 'drag-over': dragIndex === index }"
          :draggable="isManualAlbum && !selectionActive"
          @dragstart="onDragStart(photo, index)"
          @dragover.prevent="onDragOver(index)"
          @dragend="onDragEnd"
        >
          <MediaCard
            :path="photo"
            :selected="selectedIds.includes(photo.id)"
            :selection-mode="selectedIds.length > 0"
            @click="openViewer(index)"
            @select="toggleSelection"
            @toggle-favorite="handleToggleFavorite"
          />
        </div>
      </div>
      <div ref="prefetchSentinel" style="height: 1px"></div>

      <div
        v-if="!searching && items.length === 0 && !loadingContents"
        class="empty-state-container d-flex flex-column align-center justify-center text-center"
      >
        <div class="empty-state-icon mb-6">
          <v-icon size="80" color="rgba(var(--v-theme-on-surface), 0.25)">mdi-image-outline</v-icon>
        </div>
        <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2">
          {{ $t('albums.empty_album') }}
        </h3>
        <p class="text-body-1 text-medium-emphasis max-w-400 mx-auto mb-8">
          {{ $t('albums.empty_album_hint') }}
        </p>
      </div>

      <div
        v-else-if="searching && displayItems.length === 0 && !searchLoading"
        class="empty-state-container d-flex flex-column align-center justify-center text-center"
      >
        <div class="empty-state-icon mb-6">
          <v-icon size="80" color="rgba(var(--v-theme-on-surface), 0.25)"
            >mdi-text-search-variant</v-icon
          >
        </div>
        <h3 class="text-h5 font-weight-bold text-high-emphasis mb-2">
          {{ $t('albums.no_results_in_album', { query }) }}
        </h3>
      </div>

      <div class="loading-container py-8 d-flex justify-center">
        <v-fade-transition>
          <div v-if="loadingContents || searchLoading" class="d-flex align-center">
            <v-progress-circular
              indeterminate
              color="rgb(var(--v-theme-on-surface))"
              size="28"
              width="3"
            ></v-progress-circular>
          </div>
        </v-fade-transition>
      </div>

      <MediaViewer
        v-model="viewerOpen"
        :photos="displayItems"
        v-model:index="currentPhotoIndex"
        @update:photo="handlePhotoUpdated"
      />
    </template>

    <v-dialog v-model="newAlbumDialog" max-width="420">
      <v-card class="rounded-xl pa-6" color="surface">
        <v-btn
          icon="mdi-close"
          variant="text"
          size="small"
          class="position-absolute"
          style="top: 12px; right: 12px"
          @click="newAlbumDialog = false"
        ></v-btn>
        <h3 class="text-h6 font-weight-bold text-high-emphasis mb-4">
          {{ $t('albums.new_album') }}
        </h3>
        <v-text-field
          v-model="newAlbumName"
          :label="$t('albums.new_album_placeholder')"
          variant="outlined"
          hide-details
          @keyup.enter="createAlbum"
        ></v-text-field>
        <div class="d-flex justify-end mt-4 ga-2">
          <v-btn variant="text" @click="newAlbumDialog = false">{{ $t('common.cancel') }}</v-btn>
          <v-btn
            variant="flat"
            color="primary"
            :disabled="!newAlbumName.trim()"
            :loading="creating"
            @click="createAlbum"
          >
            {{ $t('common.create') }}
          </v-btn>
        </div>
      </v-card>
    </v-dialog>

    <v-dialog v-model="renameDialog" max-width="420">
      <v-card class="rounded-xl pa-6" color="surface">
        <v-btn
          icon="mdi-close"
          variant="text"
          size="small"
          class="position-absolute"
          style="top: 12px; right: 12px"
          @click="renameDialog = false"
        ></v-btn>
        <h3 class="text-h6 font-weight-bold text-high-emphasis mb-4">
          {{ $t('albums.rename_album') }}
        </h3>
        <v-text-field
          v-model="renameName"
          :label="$t('albums.rename_placeholder')"
          variant="outlined"
          hide-details
          @keyup.enter="renameCurrentAlbum"
        ></v-text-field>
        <div class="d-flex justify-end mt-4 ga-2">
          <v-btn variant="text" @click="renameDialog = false">{{ $t('common.cancel') }}</v-btn>
          <v-btn
            variant="flat"
            color="primary"
            :disabled="!renameName.trim()"
            @click="renameCurrentAlbum"
          >
            {{ $t('common.save') }}
          </v-btn>
        </div>
      </v-card>
    </v-dialog>

    <v-dialog v-model="confirmDelete" max-width="420">
      <v-card class="rounded-xl pa-6" color="surface">
        <v-btn
          icon="mdi-close"
          variant="text"
          size="small"
          class="position-absolute"
          style="top: 12px; right: 12px"
          @click="confirmDelete = false"
        ></v-btn>
        <h3 class="text-h6 font-weight-bold text-high-emphasis mb-2">
          {{ $t('albums.delete_confirm_title') }}
        </h3>
        <p class="text-body-2 text-medium-emphasis mb-4">{{ $t('albums.delete_confirm') }}</p>
        <div class="d-flex justify-end ga-2">
          <v-btn variant="text" @click="confirmDelete = false">{{ $t('common.cancel') }}</v-btn>
          <v-btn variant="flat" color="error" @click="deleteCurrentAlbum">
            {{ $t('common.delete') }}
          </v-btn>
        </div>
      </v-card>
    </v-dialog>

    <v-dialog v-model="shareDialog" max-width="460" content-class="share-dialog">
      <v-card class="rounded-xl" color="surface">
        <v-card-text class="pa-6">
          <div class="d-flex align-center mb-4">
            <v-avatar color="primary" variant="flat" size="44" class="mr-3 rounded-xl">
              <v-icon color="on-primary" size="22">mdi-share-variant-outline</v-icon>
            </v-avatar>
            <div>
              <h3 class="text-h6 font-weight-bold text-high-emphasis lh-sm">
                {{ $t('albums.share_album') }}
              </h3>
              <p class="text-body-2 text-medium-emphasis mb-0">
                {{ $t('albums.share_album_desc') }}
              </p>
            </div>
          </div>

          <template v-if="shareLoading">
            <div class="d-flex flex-column align-center text-medium-emphasis py-8">
              <v-progress-circular size="32" indeterminate class="mb-4" />
              <span class="text-body-2">{{ $t('albums.share_creating') }}</span>
            </div>
          </template>

          <template v-else-if="shareUrl">
            <div class="d-flex align-center mb-3">
              <v-chip
                size="small"
                class="mr-2"
                color="success"
                variant="tonal"
                density="comfortable"
              >
                <v-icon start size="16">mdi-check-circle-outline</v-icon>
                {{
                  shareMode === 'one_time'
                    ? $t('albums.share_one_time_mode')
                    : $t('albums.share_timed_mode')
                }}
                <template v-if="shareMode !== 'one_time'">
                  · {{ $t('albums.share_minutes', { minutes: shareDuration }) }}
                </template>
              </v-chip>
              <v-spacer></v-spacer>
              <v-btn
                variant="text"
                size="small"
                color="error"
                class="text-none"
                @click="stopSharing"
              >
                {{ $t('albums.stop_sharing') }}
              </v-btn>
            </div>

            <v-text-field
              :model-value="shareUrl"
              :label="$t('albums.share_link')"
              variant="outlined"
              density="comfortable"
              readonly
              :append-inner-icon="'mdi-content-copy'"
              :hint="
                shareMode === 'one_time'
                  ? $t('albums.share_one_time_hint')
                  : $t('albums.share_timed_hint', { minutes: shareDuration })
              "
              persistent-hint
              @click:append-inner="copyShareLink"
              @click:control="selectShareLink"
            ></v-text-field>

            <v-btn
              variant="flat"
              color="primary"
              class="text-none w-100 mt-1"
              :prepend-icon="'mdi-open-in-new'"
              @click="openShareLink"
            >
              {{ $t('albums.open_link') }}
            </v-btn>
          </template>

          <template v-else>
            <div class="text-body-2 font-weight-bold text-high-emphasis mb-2">
              {{ $t('albums.share_mode') }}
            </div>
            <v-btn-toggle
              v-model="shareMode"
              variant="outlined"
              color="primary"
              density="comfortable"
              divided
              class="mb-3 w-100"
            >
              <v-btn value="timed" class="text-none flex-grow-1">
                <v-icon start size="18">mdi-timer-outline</v-icon>
                {{ $t('albums.share_timed_mode') }}
              </v-btn>
              <v-btn value="one_time" class="text-none flex-grow-1">
                <v-icon start size="18">mdi-account-off-outline</v-icon>
                {{ $t('albums.share_one_time_mode') }}
              </v-btn>
            </v-btn-toggle>

            <transition name="share-fade">
              <div v-if="shareMode === 'timed'" class="mb-3">
                <div class="text-body-2 font-weight-bold text-high-emphasis mb-2">
                  {{ $t('albums.share_duration') }}
                </div>
                <div class="d-flex ga-2">
                  <v-btn
                    v-for="m in [15, 30, 45]"
                    :key="m"
                    :variant="shareDuration === m ? 'flat' : 'tonal'"
                    :color="shareDuration === m ? 'primary' : 'default'"
                    class="text-none flex-grow-1"
                    @click="shareDuration = m"
                  >
                    {{ $t('albums.share_minutes', { minutes: m }) }}
                  </v-btn>
                </div>
              </div>
            </transition>

            <v-alert
              type="info"
              variant="tonal"
              color="info"
              density="compact"
              rounded="lg"
              class="mb-3"
            >
              <div class="d-flex align-center">
                <v-icon size="18" class="mr-2 mt-n1">mdi-wifi-check</v-icon>
                <div class="flex-grow-1">
                  <div class="text-body-2 text-high-emphasis">
                    {{ $t('albums.share_guests_same_network') }}
                  </div>
                  <div class="text-caption text-medium-emphasis mt-1">
                    {{ $t('albums.share_laptop_off_warning') }}
                  </div>
                </div>
              </div>
            </v-alert>

            <div class="d-flex align-center justify-space-between">
              <div class="text-caption text-medium-emphasis d-flex align-center">
                <span class="mr-1">{{ $t('albums.share_requires_signalling') }}</span>
                <a
                  :href="APP_CONNECT_URL"
                  target="_blank"
                  rel="noopener"
                  class="text-primary text-decoration-none"
                >
                  {{ $t('albums.share_upsell_cta') }}
                </a>
              </div>
              <v-btn
                variant="flat"
                color="primary"
                class="text-none"
                :loading="shareLoading"
                :prepend-icon="'mdi-link-plus'"
                @click="createShare"
              >
                {{ $t('albums.create_share_link') }}
              </v-btn>
            </div>
          </template>
        </v-card-text>
      </v-card>
    </v-dialog>

    <NameDialog
      v-model="nameDialog"
      :active-face="activeFace"
      :people="people"
      :suggestion="activeSuggestion"
      @save="handleSaveName"
      @skip="handleSkipSuggestion"
    />

    <ManageDialog
      v-model="manageDialog"
      :active-person="activePerson"
      :people="people"
      @rename="handleRenamePerson"
      @merge="handleMergePerson"
    />

    <PersonShareDialog v-model="sharePersonDialog" :person="activePerson" />

    <ClusterDialog
      v-model="clusterDialog"
      :cluster="activeCluster"
      :faces="clusterFaces"
      @remove-face="handleRemoveFace"
      @prompt-name="promptNameFromCluster"
    />

    <v-snackbar v-model="snackbar" timeout="2500" color="surface" location="bottom">
      <span class="text-body-2 text-high-emphasis">{{ snackbarText }}</span>
    </v-snackbar>
  </div>
</template>

<script setup lang="ts">
import { ref, computed, onMounted, onUnmounted, watch } from 'vue';
import { DynamicScroller, DynamicScrollerItem } from 'vue-virtual-scroller';
import 'vue-virtual-scroller/dist/vue-virtual-scroller.css';
import { useI18n } from 'vue-i18n';
import { listen } from '@/services/invoke';
import MediaCard from '@/components/MediaCard.vue';
import MediaViewer from '@/components/MediaViewer.vue';
import CollectionsTrash from '@/components/collections/CollectionsTrash.vue';
import PeopleManagePanel from '@/components/people/PeopleManagePanel.vue';
import NameDialog from '@/components/people/NameDialog.vue';
import ManageDialog from '@/components/people/ManageDialog.vue';
import PersonShareDialog from '@/components/people/PersonShareDialog.vue';
import ClusterDialog from '@/components/people/ClusterDialog.vue';
import PageLoading from '@/components/shared/PageLoading.vue';
import { useAlbumsStore } from '@/stores/albums';
import { useSearchStore } from '@/stores/search';
import { useUiStore } from '@/stores/ui';
import { useMapFilterStore } from '@/stores/mapFilter';
import { usePeople } from '@/composables/usePeople';
import {
  toggleFavorite,
  listFiles,
  startAlbumShare,
  stopAlbumShare,
  getPersonCooccurrences,
} from '@/services/tauri';
import { APP_CONNECT_URL } from '@/services/appConfig';
import { getFaceImageSrc } from '@/composables/useMediaUtils';
import { useMediaUrl } from '@/composables/useMediaUrl';
import type { Album, AlbumSection, AlbumSectionItem } from '@/types/albums';
import type { MediaItem } from '@/types/media';
import type { ListFilesOptions } from '@/types/media';
import type { Person, PersonCooccurrence, UnnamedFace, FaceNameSuggestion } from '@/types/person';

const { t } = useI18n();
const albumsStore = useAlbumsStore();
const searchStore = useSearchStore();
const uiStore = useUiStore();
const { mediaSrc, port: mediaPort, prefetchUrls } = useMediaUrl();
const {
  people,
  unnamedFaces,
  unnamedTotal,
  unnamedLoading,
  loadMoreUnnamedFaces,
  indexingCount,
  fetchData: fetchPeopleData,
  startIndexing: startPeopleIndexing,
  saveName: savePeopleName,
  renamePersonById,
  mergePersonById,
  fetchClusterFaces,
  removeFace,
  suggestNames,
  getNameCandidates,
} = usePeople();

const sections = computed(() => albumsStore.sections);
const hasAnyItems = computed(() => sections.value.some((s) => s.items.length > 0));
const openedItem = ref<AlbumSectionItem | null>(null);
const currentSectionItem = computed(() => openedItem.value);
const isManualAlbum = computed(() => openedItem.value?.kind === 'manual');
const isTrip = computed(() => openedItem.value?.kind === 'trip');

// Collection sections whose tile opens an overview grid of every item
// (People, Places, Trips, Albums) instead of diving straight into the first item.
const OVERVIEW_SECTION_IDS = ['people', 'places', 'trips', 'albums'];
const openedSection = ref<AlbumSection | null>(null);
const isSectionOverview = computed(() => openedSection.value !== null);

const tripDateRange = computed(() => {
  const album = currentSectionItem.value?.album;
  if (!album?.rule) return null;
  try {
    const rule = JSON.parse(album.rule);
    const from = rule.date_from as string | undefined;
    const to = rule.date_to as string | undefined;
    if (!from && !to) return null;
    const fmtDate = (s: string) => {
      const d = s.slice(0, 10);
      const months = [
        'Jan',
        'Feb',
        'Mar',
        'Apr',
        'May',
        'Jun',
        'Jul',
        'Aug',
        'Sep',
        'Oct',
        'Nov',
        'Dec',
      ];
      const m = parseInt(d.slice(5, 7), 10) - 1;
      const day = parseInt(d.slice(8, 10), 10);
      const year = d.slice(0, 4);
      return `${months[m]} ${day}, ${year}`;
    };
    if (from && to) {
      const fromShort = from.slice(0, 10);
      const toShort = to.slice(0, 10);
      if (fromShort === toShort) return fmtDate(from);
      if (fromShort.slice(0, 7) === toShort.slice(0, 7)) {
        const m = parseInt(fromShort.slice(5, 7), 10) - 1;
        const months = [
          'Jan',
          'Feb',
          'Mar',
          'Apr',
          'May',
          'Jun',
          'Jul',
          'Aug',
          'Sep',
          'Oct',
          'Nov',
          'Dec',
        ];
        return `${months[m]} ${parseInt(fromShort.slice(8, 10), 10)} – ${parseInt(toShort.slice(8, 10), 10)}, ${fromShort.slice(0, 4)}`;
      }
      return `${fmtDate(from)} – ${fmtDate(to)}`;
    }
    return from ? fmtDate(from) : fmtDate(to!);
  } catch {
    return null;
  }
});

const PAGE_SIZE = 40;
const items = ref<MediaItem[]>([]);
const searchResults = ref<MediaItem[]>([]);
const itemsMap = ref<Record<string, MediaItem>>({});
const loadingContents = ref(false);
const searchLoading = ref(false);
const allLoaded = ref(false);
const offset = ref(0);
const query = ref('');
const viewerOpen = ref(false);
const currentPhotoIndex = ref(0);
const selectedIds = ref<(string | number)[]>([]);
const columns = ref(3);
let resizeTimer: ReturnType<typeof setTimeout> | null = null;
let resizeListener: (() => void) | null = null;

const newAlbumDialog = ref(false);
const newAlbumName = ref('');
const creating = ref(false);
const renameDialog = ref(false);
const renameName = ref('');
const confirmDelete = ref(false);
const shareDialog = ref(false);
const shareUrl = ref('');
const shareLoading = ref(false);
const shareMode = ref<'timed' | 'one_time'>('timed');
const shareDuration = ref(15);
const snackbar = ref(false);
const snackbarText = ref('');

const nameDialog = ref(false);
const manageDialog = ref(false);
const sharePersonDialog = ref(false);
const clusterDialog = ref(false);
const activeFace = ref<Person | null>(null);
const activeSuggestion = ref<FaceNameSuggestion | null>(null);
const suggestions = ref<FaceNameSuggestion[]>([]);
const suggestionIndex = ref(0);
const activePerson = ref<Person | null>(null);
const activeCluster = ref<Person | null>(null);
const clusterFaces = ref<UnnamedFace[]>([]);
// Person gallery multi-person filter state
const personFilterInclude = ref<string[]>([]);
const personFilterExclude = ref<string[]>([]);
const personFilterMatch = ref<'and' | 'or'>('and');
const personCooccurrences = ref<PersonCooccurrence[]>([]);
const personFilterLoading = ref(false);
const prefetchSentinel = ref<HTMLDivElement | null>(null);
let prefetchObserver: IntersectionObserver | null = null;
const showPeopleManageFallback = computed(
  () =>
    namedPeopleCount.value === 0 &&
    (unnamedTotal.value > 0 || unnamedFaces.value.length > 0 || indexingCount.value > 0),
);

const searching = computed(() => query.value.trim().length > 0);
const selectionActive = computed(() => selectedIds.value.length > 0);
const displayItems = computed(() => (searching.value ? searchResults.value : items.value));

const albumBenefits = computed(() => [
  { icon: 'mdi-image-multiple-outline', text: t('albums.benefit_organize') },
  { icon: 'mdi-auto-fix', text: t('albums.benefit_smart') },
  { icon: 'mdi-shield-lock-outline', text: t('albums.benefit_private') },
]);

// Grid sections for the 2x2 tile layout (favorites, trash, people, places, trips, albums, documents)
const gridSections = computed(() => {
  return sections.value.filter((s) =>
    ['favorites', 'trash', 'people', 'places', 'trips', 'smart', 'albums', 'documents'].includes(
      s.id,
    ),
  );
});

// Trash view state (the list itself lives in CollectionsTrash.vue)
const trashView = ref(false);
const trashCount = computed(() => {
  const trashSection = sections.value.find((s) => s.id === 'trash');
  return trashSection?.items[0]?.count ?? 0;
});
const namedPeopleCount = computed(
  () => sections.value.find((s) => s.id === 'people')?.items.length ?? 0,
);

const useVirtualScroller = computed(
  () => typeof IntersectionObserver !== 'undefined' && displayItems.value.length > 48,
);

const virtualItems = computed(() => {
  const cols = columns.value;
  const rows: Array<{ type: 'row'; key: string; startIndex: number; photos: MediaItem[] }> = [];
  for (let i = 0; i < displayItems.value.length; i += cols) {
    rows.push({
      type: 'row',
      key: `r-${i}-${displayItems.value[i]?.id}`,
      startIndex: i,
      photos: displayItems.value.slice(i, i + cols),
    });
  }
  return rows;
});

const dragId = ref<string | null>(null);
const dragIndex = ref<number | null>(null);

function showMessage(message: string): void {
  snackbarText.value = message;
  snackbar.value = true;
}

function sectionTitle(sectionId: string): string {
  return t(`albums.section_${sectionId}`);
}

/** Display name for a person chip: name if known, else nothing (no raw UUIDs). */
function personName(personId: string): string | null {
  const person = people.value.find((p) => String(p.id) === personId);
  if (person) return person.name;
  const co = personCooccurrences.value.find((c) => c.person_id === personId);
  return co ? (co.person_name ?? null) : null;
}

/** Face thumbnail src for a person chip. */
function personFaceSrc(personId: string): string | undefined {
  const person = people.value.find((p) => String(p.id) === personId);
  if (person?.representative_crop) {
    return getFaceImageSrc(person.representative_crop, person.encoded);
  }
  const co = personCooccurrences.value.find((c) => c.person_id === personId);
  if (co?.representative_crop) {
    return getFaceImageSrc(co.representative_crop, co.representative_encoded);
  }
  return undefined;
}

/** Plural-aware "{count} photos/people/…" label. */
function countLabel(key: string, count: number): string {
  return t(`albums.${key}`, { count }, count);
}

/** Secondary line under a collection tile title (e.g. "38 trips"). */
function sectionSubtitle(section: AlbumSection): string {
  const count = section.items.length;
  switch (section.id) {
    case 'favorites':
      // The favorites section carries one pseudo-item per cover but every item
      // stores the true favorite total in `count`; don't report the cover cap.
      return countLabel('count_photos', section.items[0]?.count ?? count);
    case 'people': {
      const base = countLabel('count_people', count);
      const unnamed = unnamedTotal.value;
      return unnamed > 0 ? `${base} · ${t('people.unnamed_count', { count: unnamed })}` : base;
    }
    case 'trips':
      return countLabel('count_trips', count);
    case 'places':
      return countLabel('count_places', count);
    case 'albums':
    case 'smart':
      return countLabel('count_albums', count);
    case 'documents':
      return countLabel('count_documents', count);
    case 'trash':
      return t('albums.items_count', { count: trashCount.value });
    default:
      return t('albums.items_count', { count });
  }
}

/** Secondary label on an overview tile (e.g. "1,381 photos"). */
function overviewItemCount(item: AlbumSectionItem): string {
  return countLabel('count_photos', item.count ?? 0);
}

/** Reactive `` src for a collection tile. Resolves via the mode-aware
 *  media seam (webHost/guest/tauri).
 *
 *  Stored `cover_encoded` data URLs and face crops resolve synchronously. When
 *  a tile needs the media seam, resolution is kicked off once per tile and the
 *  result lands in `tileSrcCache`; we deliberately do NOT create a watcher/ref
 *  here because this runs inside the render function. Creating watchers during
 *  render leaks them on every re-render and drove the Collections page to a
 *  renderer OOM. The cache key includes the media-server port so a port change
 *  re-resolves instead of showing a stale URL.
 */
const tileSrcCache = ref(new Map<string, string>());
const tileSrcPending = new Set<string>();

function tileKey(item: AlbumSectionItem): string {
  const coverId = item.album?.cover_photo_id ?? '';
  return `${item.kind}:${item.id}:${coverId}:${mediaPort.value ?? 'x'}`;
}

function tileMediaItem(item: AlbumSectionItem): MediaItem {
  return {
    ...item,
    id: item.album?.cover_photo_id ?? item.id,
    encoded: item.cover_encoded ?? '',
    location: item.cover_location ?? '',
  } as unknown as MediaItem;
}

/** Sync read for templates: returns the resolved src (or undefined while the
 *  media seam resolves in the background). */
function tileSrcVal(item: AlbumSectionItem): string | undefined {
  if (item.kind === 'person') {
    return getFaceImageSrc(item.cover_crop, item.cover_encoded) || undefined;
  }
  if (item.cover_encoded) return item.cover_encoded;
  const key = tileKey(item);
  const cached = tileSrcCache.value.get(key);
  if (cached !== undefined) return cached || undefined;
  if (!tileSrcPending.has(key)) {
    tileSrcPending.add(key);
    void mediaSrc(tileMediaItem(item), 'thumb').then((src) => {
      tileSrcCache.value.set(key, src ?? '');
      tileSrcPending.delete(key);
    });
  }
  return undefined;
}

function tileIcon(kind: string): string {
  switch (kind) {
    case 'person':
      return 'mdi-account-circle';
    case 'trip':
      return 'mdi-airplane';
    case 'smart':
      return 'mdi-auto-fix';
    case 'favorites':
      return 'mdi-heart';
    case 'trash':
      return 'mdi-delete-outline';
    case 'places':
      return 'mdi-map-marker';
    case 'albums':
      return 'mdi-image-multiple-outline';
    case 'documents':
      return 'mdi-file-document-outline';
    default:
      return 'mdi-image-multiple-outline';
  }
}

function itemIcon(item: AlbumSectionItem): string {
  switch (item.kind) {
    case 'person':
      return 'mdi-account-circle';
    case 'trip':
      return 'mdi-airplane';
    case 'smart':
      return 'mdi-auto-fix';
    case 'location':
      return 'mdi-map-marker';
    default:
      return 'mdi-image-multiple-outline';
  }
}

function kindLabel(kind: string): string {
  switch (kind) {
    case 'person':
      return t('albums.kind_person');
    case 'trip':
      return t('albums.kind_trip');
    case 'smart':
      return t('albums.kind_smart');
    case 'favorites':
      return t('albums.kind_favorites');
    case 'trash':
      return t('albums.kind_trash');
    case 'location':
      return t('albums.kind_location');
    case 'document':
      return t('albums.kind_document');
    default:
      return t('albums.kind_album');
  }
}

function resetContents(): void {
  items.value = [];
  itemsMap.value = {};
  searchResults.value = [];
  offset.value = 0;
  allLoaded.value = false;
  query.value = '';
  clearSelection();
}

function openAlbum(album: Album): void {
  openedItem.value = {
    id: album.id,
    name: album.name,
    count: album.item_count,
    cover_encoded: null,
    cover_location: null,
    cover_crop: null,
    kind: album.kind,
    album,
  };
  albumsStore.currentAlbumId = album.id;
  resetContents();
  void loadContents();
}

function openSectionItem(item: AlbumSectionItem): void {
  openedItem.value = item;
  albumsStore.currentAlbumId = item.id;
  resetContents();
  void loadContents();
  if (isPersonItem(item)) {
    void fetchPersonCooccurrences(item.id.slice('person:'.length));
  }
}

async function fetchPersonCooccurrences(personId: string): Promise<void> {
  personFilterLoading.value = true;
  try {
    personCooccurrences.value = await getPersonCooccurrences(personId);
  } catch {
    personCooccurrences.value = [];
  } finally {
    personFilterLoading.value = false;
  }
}

function isPersonFilterActive(): boolean {
  return (
    personFilterInclude.value.length > 0 ||
    personFilterExclude.value.length > 0 ||
    personFilterMatch.value !== 'and'
  );
}

function togglePersonInclude(personId: string): void {
  const idx = personFilterInclude.value.indexOf(personId);
  if (idx >= 0) {
    personFilterInclude.value.splice(idx, 1);
  } else {
    personFilterInclude.value.push(personId);
  }
  // Reload with new filter
  offset.value = 0;
  items.value = [];
  allLoaded.value = false;
  void loadContents();
}

function togglePersonExclude(personId: string): void {
  const idx = personFilterExclude.value.indexOf(personId);
  if (idx >= 0) {
    personFilterExclude.value.splice(idx, 1);
  } else {
    personFilterExclude.value.push(personId);
  }
  // Reload with new filter
  offset.value = 0;
  items.value = [];
  allLoaded.value = false;
  void loadContents();
}

function setPersonMatch(match: 'and' | 'or'): void {
  personFilterMatch.value = match;
  offset.value = 0;
  items.value = [];
  allLoaded.value = false;
  void loadContents();
}

function clearPersonFilters(): void {
  personFilterInclude.value = [];
  personFilterExclude.value = [];
  personFilterMatch.value = 'and';
  personCooccurrences.value = [];
  offset.value = 0;
  items.value = [];
  allLoaded.value = false;
  void loadContents();
}

function onSectionTileClick(section: AlbumSection): void {
  if (section.id === 'trash') {
    trashView.value = true;
    return;
  }
  if (OVERVIEW_SECTION_IDS.includes(section.id)) {
    openSection(section);
  } else {
    openSectionItem(section.items[0]);
  }
}

function openSection(section: AlbumSection): void {
  openedSection.value = section;
  openedItem.value = null;
  albumsStore.currentAlbumId = null;
  resetContents();
}

function openItemFromSection(item: AlbumSectionItem): void {
  openedItem.value = item;
  albumsStore.currentAlbumId = item.id;
  resetContents();
  void loadContents();
  if (isPersonItem(item)) {
    void fetchPersonCooccurrences(item.id.slice('person:'.length));
  }
}

function closeSection(): void {
  openedSection.value = null;
  openedItem.value = null;
  albumsStore.currentAlbumId = null;
  resetContents();
  clearPersonFilters();
}

function closeAlbum(): void {
  openedItem.value = null;
  albumsStore.currentAlbumId = null;
  resetContents();
  clearPersonFilters();
}

function openTripMap(): void {
  const album = openedItem.value?.album;
  if (!album?.rule) return;
  try {
    const rule = JSON.parse(album.rule);
    uiStore.setPage('location');
    const mapStore = useMapFilterStore();
    mapStore.setDateRange(rule.date_from ?? null, rule.date_to ?? null);
  } catch {
    uiStore.setPage('location');
  }
}

function editSmartAlbumRules(): void {
  const album = openedItem.value?.album;
  if (!album || album.kind !== 'smart' || !album.rule) return;
  try {
    const rule = JSON.parse(album.rule) as Record<string, unknown>;
    void searchStore.applyRule(rule);
  } catch (error) {
    console.error('[Albums] Failed to parse smart album rule:', error);
    return;
  }
  albumsStore.startEditingSmartAlbum(album);
  uiStore.setPage('home');
  closeAlbum();
}

function isPersonItem(item: AlbumSectionItem): boolean {
  return item.kind === 'person' && item.id.startsWith('person:');
}

function openManagePerson(): void {
  const item = openedItem.value;
  if (!item || !isPersonItem(item)) return;
  // Person ids are TEXT (UUIDs) in the database, so compare as strings.
  const personId = item.id.slice('person:'.length);
  activePerson.value = people.value.find((p) => String(p.id) === personId) ?? null;
  manageDialog.value = true;
}

function openSharePerson(): void {
  const item = openedItem.value;
  if (!item || !isPersonItem(item)) return;
  const personId = item.id.slice('person:'.length);
  activePerson.value = people.value.find((p) => String(p.id) === personId) ?? null;
  sharePersonDialog.value = true;
}

function promptName(group: Person): void {
  activeFace.value = group;
  // Prefer a suggestion we already have (e.g. the bulk review queue), then
  // fall back to the lazily computed candidate list. The dialog opens right
  // away so the face is visible while a first-time scan runs.
  const loadedIndex = suggestions.value.findIndex((s) => s.unnamed_person_id === String(group.id));
  suggestionIndex.value = loadedIndex >= 0 ? loadedIndex : 0;
  activeSuggestion.value = loadedIndex >= 0 ? suggestions.value[loadedIndex] : null;
  nameDialog.value = true;
  if (activeSuggestion.value === null) {
    const groupId = String(group.id);
    void getNameCandidates().then((candidates) => {
      // Ignore late results if the user closed the dialog or moved on.
      if (!nameDialog.value || String(activeFace.value?.id) !== groupId) return;
      activeSuggestion.value = candidates.find((s) => s.unnamed_person_id === groupId) ?? null;
    });
  }
}

function promptNameFromCluster(): void {
  if (activeCluster.value) promptName(activeCluster.value);
}

async function handleViewCluster(group: Person): Promise<void> {
  activeCluster.value = group;
  clusterFaces.value = await fetchClusterFaces(group.id);
  clusterDialog.value = true;
}

async function handleSaveName(
  faceId: number | string,
  name: string,
  groupId: number | string | null = null,
): Promise<void> {
  // True when the dialog was opened via "Suggest names" (no specific face card
  // was clicked). In that case keep walking the suggestion queue after saving.
  const fromSuggestionQueue = activeFace.value === null && activeSuggestion.value !== null;
  const ok = await savePeopleName(faceId, name, groupId);
  if (!ok) return;
  clusterDialog.value = false;
  await albumsStore.loadSections();
  if (fromSuggestionQueue) {
    advanceSuggestion();
  } else {
    nameDialog.value = false;
    activeFace.value = null;
  }
}

async function fetchSuggestions(): Promise<void> {
  const review = await suggestNames();
  suggestions.value = review.suggestions;
  suggestionIndex.value = 0;
  activeFace.value = null;
  activeSuggestion.value = null;
  if (review.applied > 0) {
    // High-confidence groups were merged silently; refresh the people/unnamed
    // counts and tell the user why those suggestions disappeared.
    showMessage(t('people.auto_named', { count: review.applied }));
    await fetchPeopleData();
    await albumsStore.loadSections();
  }
  if (suggestions.value.length > 0) {
    activeSuggestion.value = suggestions.value[0];
    nameDialog.value = true;
  } else {
    nameDialog.value = false;
  }
}

function advanceSuggestion(): void {
  suggestionIndex.value += 1;
  if (suggestionIndex.value < suggestions.value.length) {
    activeSuggestion.value = suggestions.value[suggestionIndex.value];
    activeFace.value = null;
    nameDialog.value = true;
  } else {
    nameDialog.value = false;
    activeSuggestion.value = null;
    activeFace.value = null;
    suggestions.value = [];
    suggestionIndex.value = 0;
  }
}

function handleSkipSuggestion(): void {
  advanceSuggestion();
}

async function handleRenamePerson(id: number, newName: string): Promise<void> {
  await renamePersonById(id, newName);
  manageDialog.value = false;
  if (openedItem.value) openedItem.value.name = newName;
  await albumsStore.loadSections();
}

async function handleMergePerson(fromId: number, toId: number): Promise<void> {
  await mergePersonById(fromId, toId);
  manageDialog.value = false;
  await albumsStore.loadSections();
}

async function handleRemoveFace(faceId: number): Promise<void> {
  const ok = await removeFace(faceId);
  if (ok) {
    clusterFaces.value = clusterFaces.value.filter((f) => f.face_id !== faceId);
    if (clusterFaces.value.length === 0) clusterDialog.value = false;
    await fetchPeopleData();
  }
}

function baseFilterOptions(): Omit<ListFilesOptions, 'offset' | 'limit'> {
  const item = openedItem.value;
  if (!item) return {};
  if (item.kind === 'person' && item.id.startsWith('person:')) {
    const personId = item.id.slice('person:'.length);
    const ids = [personId, ...personFilterInclude.value];
    return {
      personIds: ids,
      personExcludeIds: personFilterExclude.value,
      personMatch: personFilterMatch.value,
    };
  }
  if (item.kind === 'favorites') {
    return { favoritesOnly: true };
  }
  if (item.kind === 'location' && item.id.startsWith('location:')) {
    return { location: item.id.slice('location:'.length) };
  }
  if (item.kind === 'document') {
    return { papers: true };
  }
  return { albumId: item.id };
}

async function loadContents(): Promise<void> {
  const item = openedItem.value;
  if (!item) return;
  loadingContents.value = true;
  try {
    let photos: MediaItem[];
    if (
      item.kind === 'person' ||
      item.kind === 'favorites' ||
      item.kind === 'location' ||
      item.kind === 'document'
    ) {
      photos = await listFiles({
        offset: offset.value,
        limit: PAGE_SIZE,
        ...baseFilterOptions(),
      });
    } else {
      photos = await albumsStore.loadContents(item.id, offset.value, PAGE_SIZE);
    }
    for (const photo of photos) {
      itemsMap.value[String(photo.id)] = photo;
    }
    items.value = [...items.value, ...photos];
    offset.value += photos.length;
    allLoaded.value = photos.length < PAGE_SIZE;
  } catch (error) {
    console.error('[Albums] Failed to load contents:', error);
  } finally {
    loadingContents.value = false;
  }
}

function loadMore(): void {
  void loadContents();
}

let searchTimer: ReturnType<typeof setTimeout> | null = null;
watch(query, (value) => {
  if (searchTimer) clearTimeout(searchTimer);
  const albumId = albumsStore.currentAlbumId;
  if (!albumId) return;
  if (!value.trim()) {
    searchResults.value = [];
    return;
  }
  searchTimer = setTimeout(() => {
    void runSearch(albumId, value);
  }, 300);
});

async function runSearch(albumId: string, value: string): Promise<void> {
  searchLoading.value = true;
  try {
    const photos = await listFiles({
      offset: 0,
      limit: 200,
      query: value,
      albumId,
      orderBy: 'newest',
    });
    searchResults.value = photos;
  } catch (error) {
    console.error('[Albums] Failed to search album:', error);
  } finally {
    searchLoading.value = false;
  }
}

function toggleSelection(id: string | number): void {
  const index = selectedIds.value.indexOf(id);
  if (index === -1) selectedIds.value.push(id);
  else selectedIds.value.splice(index, 1);
}

function clearSelection(): void {
  selectedIds.value = [];
}

async function bulkRemoveFromAlbum(): Promise<void> {
  const albumId = albumsStore.currentAlbumId;
  if (!albumId) return;
  const ids = selectedIds.value.map(String);
  await albumsStore.removeItems(albumId, ids);
  items.value = items.value.filter((photo) => !ids.includes(String(photo.id)));
  searchResults.value = searchResults.value.filter((photo) => !ids.includes(String(photo.id)));
  showMessage(t('albums.removed_from_album', { count: ids.length }));
  clearSelection();
}

function openViewer(index: number): void {
  if (selectionActive.value) return;
  currentPhotoIndex.value = index;
  viewerOpen.value = true;
}

async function handleToggleFavorite(id: string | number): Promise<void> {
  try {
    const isNowFavorite = await toggleFavorite(id as number);
    const photo = itemsMap.value[String(id)];
    if (photo) photo.favorite = isNowFavorite;
  } catch (err) {
    console.error('Failed to toggle favorite:', err);
  }
}
function handlePhotoUpdated(updatedPhoto: MediaItem): void {
  const existing = itemsMap.value[String(updatedPhoto.id)];
  if (existing) {
    Object.assign(existing, updatedPhoto);
  }
}

function onDragStart(photo: MediaItem, index: number): void {
  dragId.value = String(photo.id);
  dragIndex.value = index;
}

function onDragOver(index: number): void {
  if (dragIndex.value !== null && dragIndex.value !== index) {
    dragIndex.value = index;
  }
}

function onDragEnd(): void {
  dragId.value = null;
  dragIndex.value = null;
}

async function onDrop(): Promise<void> {
  const albumId = albumsStore.currentAlbumId;
  if (!isManualAlbum.value || !albumId || !dragId.value || dragIndex.value === null) return;
  const orderedIds = items.value.map((photo) => String(photo.id));
  const from = orderedIds.indexOf(dragId.value);
  if (from === -1 || from === dragIndex.value) {
    onDragEnd();
    return;
  }
  const [moved] = orderedIds.splice(from, 1);
  orderedIds.splice(dragIndex.value, 0, moved);
  const before = items.value.map((photo) => String(photo.id));
  if (JSON.stringify(before) === JSON.stringify(orderedIds)) {
    onDragEnd();
    return;
  }
  items.value = orderedIds.map((id) => itemsMap.value[id]).filter(Boolean);
  await albumsStore.reorderItems(albumId, orderedIds);
  onDragEnd();
}

function openNewAlbumDialog(): void {
  newAlbumName.value = '';
  newAlbumDialog.value = true;
}

async function createAlbum(): Promise<void> {
  const name = newAlbumName.value.trim();
  if (!name || creating.value) return;
  creating.value = true;
  try {
    const album = await albumsStore.createAlbum(name);
    if (album) {
      newAlbumDialog.value = false;
      openAlbum(album);
    }
  } finally {
    creating.value = false;
  }
}

function openRenameDialog(): void {
  if (!openedItem.value) return;
  renameName.value = openedItem.value.name;
  renameDialog.value = true;
}

async function shareAlbum(): Promise<void> {
  const album = currentSectionItem.value?.album;
  if (!album) return;
  shareLoading.value = false;
  shareMode.value = 'timed';
  shareDuration.value = 15;
  shareUrl.value = '';
  shareDialog.value = true;
}

async function createShare(): Promise<void> {
  const album = currentSectionItem.value?.album;
  if (!album || shareLoading.value) return;
  shareLoading.value = true;
  shareUrl.value = '';
  try {
    const info = await startAlbumShare(album.id, shareMode.value, shareDuration.value);
    shareUrl.value = info.url;
  } catch (error) {
    showMessage(`${t('albums.share_error')}: ${error}`);
  } finally {
    shareLoading.value = false;
  }
}

async function copyShareLink(): Promise<void> {
  if (!shareUrl.value) return;
  try {
    await navigator.clipboard.writeText(shareUrl.value);
    showMessage(t('albums.share_link_copied'));
  } catch {
    showMessage(t('media_viewer.copy_failed'));
  }
}

function selectShareLink(event: MouseEvent): void {
  const input = (event.currentTarget as HTMLElement | null)?.querySelector('input');
  if (input) {
    input.select();
    input.setSelectionRange(0, input.value.length);
  }
}

function openShareLink(): void {
  if (shareUrl.value) window.open(shareUrl.value, '_blank', 'noopener');
}

async function stopSharing(): Promise<void> {
  shareLoading.value = true;
  try {
    await stopAlbumShare();
    shareUrl.value = '';
  } catch (error) {
    showMessage(`${t('albums.share_error')}: ${error}`);
  } finally {
    shareLoading.value = false;
  }
}

async function renameCurrentAlbum(): Promise<void> {
  const name = renameName.value.trim();
  const item = openedItem.value;
  if (!name || !item?.album) return;
  await albumsStore.renameAlbum(item.album.id, name);
  item.name = name;
  renameDialog.value = false;
}

async function deleteCurrentAlbum(): Promise<void> {
  const item = openedItem.value;
  if (!item?.album) return;
  const name = item.name;
  await albumsStore.deleteAlbum(item.album.id);
  confirmDelete.value = false;
  closeAlbum();
  showMessage(t('albums.delete_confirm_title') + ': ' + name);
}

function computeColumns(): void {
  const width = window.innerWidth;
  if (width < 640) columns.value = 2;
  else if (width < 1024) columns.value = 3;
  else columns.value = 5;
}

let unlistenRefreshed: (() => void) | null = null;
let unlistenShareOneTime: (() => void) | null = null;

onMounted(async () => {
  computeColumns();
  // Debounce resize so dragging the window edge doesn't re-layout the whole
  // grid on every pixel event.
  const debouncedComputeColumns = () => {
    if (resizeTimer) clearTimeout(resizeTimer);
    resizeTimer = setTimeout(computeColumns, 150);
  };
  resizeListener = debouncedComputeColumns;
  window.addEventListener('resize', debouncedComputeColumns);
  void albumsStore.loadSections();
  unlistenRefreshed = await listen('photos-refreshed', () => {
    void albumsStore.loadSections();
  });
  unlistenShareOneTime = await listen('share-one-time-done', () => {
    void (async () => {
      try {
        await stopAlbumShare();
      } catch {
        // ignore
      }
      shareUrl.value = '';
      showMessage(t('albums.share_one_time_ended'));
    })();
  });
  // Re-query sections when a guest views a shared album so its tile count
  // stays fresh.
  void listen('album-share-viewed', () => {
    void albumsStore.loadSections();
  });

  // Load more items and prefetch their thumbnail URLs as the user scrolls
  // near the bottom of the grid, so the next page is ready before it comes
  // into view. The sentinel only exists while a section/album is open, so the
  // observer is (re)attached whenever the template ref appears.
  watch(
    prefetchSentinel,
    (el) => {
      prefetchObserver?.disconnect();
      prefetchObserver = null;
      if (!el) return;
      prefetchObserver = new IntersectionObserver(
        (entries) => {
          const entry = entries[0];
          if (!entry || !entry.isIntersecting) return;
          if (loadingContents.value || allLoaded.value) return;
          void loadMore();
          const start = displayItems.value.length;
          const batch = displayItems.value.slice(Math.max(0, start - 10), start);
          if (batch.length > 0) {
            void prefetchUrls(batch, 'thumb');
          }
        },
        { threshold: 0, rootMargin: '1500px' },
      );
      prefetchObserver.observe(el);
    },
    { flush: 'post' },
  );
});

onUnmounted(() => {
  if (resizeTimer) clearTimeout(resizeTimer);
  if (resizeListener) window.removeEventListener('resize', resizeListener);
  if (searchTimer) clearTimeout(searchTimer);
  prefetchObserver?.disconnect();
  prefetchObserver = null;
  unlistenRefreshed?.();
  unlistenShareOneTime?.();
});
</script>

<style scoped>
.albums-container {
  width: 100%;
  margin: 0 auto;
}

/* Use the full available width on desktop so collections (incl. New Faces /
   PeopleManagePanel) span the window on maximized screens, matching the
   gallery. On very wide/ultrawide layouts keep the tiles from stretching too
   far by capping the content, but leave it generous vs. the old 980px band. */
@media (min-width: 1600px) {
  .albums-container {
    max-width: 1560px;
  }
}

.collections-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(240px, 1fr));
  gap: 16px;
  padding: 0 8px;
}

.collection-tile {
  cursor: pointer;
  border-radius: 18px;
  overflow: hidden;
  background: rgb(var(--v-theme-surface-light));
  transition:
    transform 0.18s ease,
    box-shadow 0.18s ease,
    border-color 0.18s ease;
  border: 1px solid rgba(var(--v-theme-on-surface), 0.07);
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
  display: flex;
  flex-direction: column;
  outline: none;
}

.collection-tile:hover,
.collection-tile:focus-visible {
  transform: translateY(-3px);
  box-shadow: 0 10px 28px rgba(0, 0, 0, 0.16);
  border-color: rgba(var(--v-theme-primary), 0.35);
}

.collection-tile:focus-visible {
  outline: 2px solid rgb(var(--v-theme-primary));
  outline-offset: 2px;
}

.collection-tile:active {
  transform: translateY(-1px) scale(0.995);
}

.tile-preview {
  aspect-ratio: 16 / 10;
  overflow: hidden;
  position: relative;
  background: rgb(var(--v-theme-surface-variant));
}

.tile-cover-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.tile-cover-placeholder {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: linear-gradient(
    135deg,
    rgba(var(--v-theme-primary), 0.08) 0%,
    rgba(var(--v-theme-primary), 0.02) 100%
  );
  color: rgba(var(--v-theme-on-surface), 0.35);
}

.tile-cover-placeholder v-icon {
  opacity: 0.6;
}

.tile-mosaic {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 2px;
  height: 100%;
}

.mosaic-img {
  width: 100%;
  height: 100%;
  object-fit: cover;
}

.mosaic-placeholder {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  background: rgb(var(--v-theme-surface-light));
  color: rgba(var(--v-theme-on-surface), 0.25);
}

.tile-scrim {
  position: absolute;
  inset: 0;
  pointer-events: none;
  background: linear-gradient(
    to top,
    rgba(0, 0, 0, 0.28) 0%,
    rgba(0, 0, 0, 0.04) 34%,
    transparent 55%
  );
}

.tile-icon {
  position: absolute;
  top: 10px;
  left: 10px;
  z-index: 2;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 28px;
  height: 28px;
  border-radius: 9px;
  color: #fff;
  background: rgba(20, 20, 24, 0.4);
  backdrop-filter: blur(8px);
}

.tile-label {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  grid-template-rows: auto auto;
  align-items: center;
  column-gap: 8px;
  padding: 12px 14px 14px;
  flex-shrink: 0;
}
.tile-title {
  grid-column: 1;
  grid-row: 1;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tile-subtitle {
  grid-column: 1;
  grid-row: 2;
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.tile-chevron {
  grid-column: 2;
  grid-row: 1 / span 2;
  opacity: 0.35;
  transition:
    transform 0.18s ease,
    opacity 0.18s ease;
}
.collection-tile:hover .tile-chevron {
  opacity: 0.85;
  transform: translateX(2px);
}

/* Section overview (People / Places / Trips / Albums) */
.overview-grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
  gap: 14px;
  padding: 0 8px;
}
.overview-tile {
  background: transparent;
  border-color: transparent;
  box-shadow: none;
  border-radius: 16px;
  overflow: visible;
}
.overview-tile:hover,
.overview-tile:focus-visible {
  box-shadow: none;
  border-color: transparent;
  transform: translateY(-2px);
}
.overview-cover {
  position: relative;
  aspect-ratio: 4 / 3;
  overflow: hidden;
  border-radius: 16px;
  background: rgb(var(--v-theme-surface-variant));
  border: 1px solid rgba(var(--v-theme-on-surface), 0.07);
}
.overview-cover .tile-cover-img {
  transition: transform 0.35s cubic-bezier(0.4, 0, 0.2, 1);
}
.overview-tile:hover .tile-cover-img {
  transform: scale(1.05);
}
.overview-scrim {
  position: absolute;
  inset: 0;
  background: linear-gradient(
    to top,
    rgba(0, 0, 0, 0.72) 0%,
    rgba(0, 0, 0, 0.18) 44%,
    transparent 68%
  );
}
.overview-meta {
  position: absolute;
  left: 12px;
  right: 12px;
  bottom: 10px;
  z-index: 2;
  color: #fff;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.overview-name {
  font-weight: 700;
  font-size: 0.92rem;
  line-height: 1.2;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  text-shadow: 0 1px 8px rgba(0, 0, 0, 0.5);
}
.overview-count {
  font-size: 0.72rem;
  opacity: 0.85;
}
.overview-share {
  position: absolute;
  top: 10px;
  right: 10px;
  z-index: 2;
  padding: 2px 8px;
  border-radius: 999px;
  background: rgba(0, 0, 0, 0.55);
  color: #fff;
  backdrop-filter: blur(6px);
}
.section-header {
  gap: 4px;
}
.section-back-btn {
  flex-shrink: 0;
}
.overview-heading {
  display: flex;
  align-items: center;
  gap: 8px;
  margin-bottom: 12px;
  font-size: 0.72rem;
  font-weight: 700;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: rgba(var(--v-theme-on-surface), 0.6);
}
.overview-heading-count {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 20px;
  height: 20px;
  padding: 0 6px;
  border-radius: 999px;
  background: rgba(var(--v-theme-primary), 0.12);
  color: rgb(var(--v-theme-primary));
  font-size: 0.7rem;
  letter-spacing: 0;
}

.section-title {
  text-transform: uppercase;
  letter-spacing: 0.06em;
  font-size: 12px;
}

.photo-row {
  display: grid;
  gap: 0;
}

.drag-item {
  border-radius: 8px;
  transition:
    opacity 0.2s ease,
    transform 0.2s ease;
}

.drag-item.drag-over {
  opacity: 0.5;
  transform: scale(0.96);
}

.empty-state-icon {
  width: 120px;
  height: 120px;
  border-radius: 9999px;
  background: rgb(var(--v-theme-surface-light));
  display: flex;
  align-items: center;
  justify-content: center;
}

.create-album-card {
  width: 100%;
  max-width: 340px;
  padding: 32px 24px;
  border-radius: 20px;
  background: rgb(var(--v-theme-surface-light));
  border: 1px solid rgba(var(--v-theme-on-surface), 0.08);
  cursor: pointer;
  transition:
    transform 0.2s cubic-bezier(0.4, 0, 0.2, 1),
    box-shadow 0.2s cubic-bezier(0.4, 0, 0.2, 1);
}

.create-album-card:hover {
  transform: translateY(-2px) scale(1.01);
  box-shadow: 0 8px 24px rgba(0, 0, 0, 0.12);
}

.create-album-card:active {
  transform: scale(0.98);
}

.create-album-card:focus-visible {
  outline: 2px solid rgb(var(--v-theme-primary));
  outline-offset: 2px;
}

.create-album-icon {
  width: 64px;
  height: 64px;
  margin-left: auto;
  margin-right: auto;
  border-radius: 9999px;
  background: rgba(var(--v-theme-primary), 0.12);
  display: flex;
  align-items: center;
  justify-content: center;
}

.benefit-list {
  display: flex;
  flex-direction: column;
  gap: 10px;
}

.benefit-item {
  display: flex;
  align-items: center;
  gap: 10px;
}

@media (max-width: 600px) {
  .empty-state-icon {
    width: 88px;
    height: 88px;
  }

  .empty-state-icon :deep(.v-icon),
  .empty-state-container > .v-icon {
    font-size: 48px !important;
  }

  .create-album-card {
    padding: 24px 18px;
    max-width: 100%;
  }
}

.bulk-toolbar-container {
  position: fixed;
  bottom: 88px;
  left: 0;
  right: 0;
  display: flex;
  justify-content: center;
  pointer-events: none;
  z-index: 1800;
}

.bulk-toolbar {
  pointer-events: auto;
}

.share-fade-enter-active,
.share-fade-leave-active {
  transition:
    opacity 0.2s ease,
    transform 0.2s ease;
}
.share-fade-enter-from {
  opacity: 0;
  transform: translateY(-6px);
}
.share-fade-leave-to {
  opacity: 0;
  transform: translateY(-6px);
}

/* Person multi-filter face buttons */
.person-filter-bar {
  gap: 8px;
}
.person-cooccur-bar {
  gap: 8px;
}

.person-face-btn {
  position: relative;
  width: 42px;
  height: 42px;
  padding: 0;
  border: none;
  border-radius: 50%;
  background: rgb(var(--v-theme-surface-variant));
  box-shadow: 0 0 0 2px rgba(var(--v-theme-on-surface), 0.1);
  cursor: pointer;
  transition:
    transform 0.15s ease,
    box-shadow 0.15s ease;
}
.person-face-btn:hover {
  transform: translateY(-1px);
  box-shadow: 0 0 0 2px rgba(var(--v-theme-on-surface), 0.3);
}
.person-face-btn.is-include {
  box-shadow: 0 0 0 2px rgb(var(--v-theme-primary));
}
.person-face-btn.is-exclude {
  box-shadow: 0 0 0 2px rgb(var(--v-theme-error));
}
.person-face-btn.is-exclude .person-face-img {
  filter: grayscale(0.7);
  opacity: 0.75;
}
.person-face-img {
  display: block;
  width: 100%;
  height: 100%;
  border-radius: 50%;
  object-fit: cover;
}
.person-face-badge {
  position: absolute;
  right: -1px;
  bottom: -1px;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: rgb(var(--v-theme-surface));
  color: rgb(var(--v-theme-on-surface));
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.35);
}
.person-face-btn.is-exclude .person-face-badge {
  background: rgb(var(--v-theme-error));
  color: rgb(var(--v-theme-on-error));
}
</style>
