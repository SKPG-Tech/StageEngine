use iced::widget::{Space, canvas, column, container, mouse_area, row, stack};
use iced::{Element, Event, Length, Point, Subscription, Task, keyboard, mouse, time};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::audio;
use crate::ui;

pub type EntryIndex = (usize, Option<usize>);

#[derive(Debug, Clone)]
pub enum Message {
    OpenFilePicker,
    AddCues(Vec<PathBuf>),
    PlayCue(EntryIndex, bool),
    StopAll,
    StopIndex(usize),
    SelectCue(EntryIndex),
    RemoveCue(EntryIndex),
    MoveCue(EntryIndex, bool),
    StartRename(EntryIndex),
    RenameInput(String),
    FinishRename,
    CancelRename,
    WaveformCreated(usize, audio::WaveformData),
    UpdateCueStart(EntryIndex, Duration),
    UpdateCueEnd(EntryIndex, Duration),
    UpdateCueVolume(EntryIndex, f32),
    UpdateCueGain(EntryIndex, f32),
    SeekCue(EntryIndex, Duration),
    SeekCueDragging(EntryIndex, Duration),
    EndSeek(EntryIndex, Duration),
    TogglePause(usize),
    Tick(Instant),
    ClearAll,
    EventOccurred(Event, iced::window::Id),
    SidePanelResized(f32),
    BottomPanelResized(f32),
    StartResizingSide,
    StartResizingBottom,
    StopResizing,
    CueHovered(Option<usize>),
    StartDraggingCue(usize),
    MouseMoved(Point),
    CueNoteChanged(EntryIndex, String),
    NoteClicked(EntryIndex),
    FinishNoteEdit,
    SetInfiniteLoop(EntryIndex, bool),
    SetLoopCount(EntryIndex, u32),
    IncrementLoopCount(EntryIndex),
    DecrementLoopCount(EntryIndex),
    SelectBottomTab(BottomTab),
    // Group operations
    CreateGroup,
    ToggleGroupCollapse(usize),
    MoveToGroup(EntryIndex, usize),
    MoveOutOfGroup(usize, usize),
    Deselect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BottomTab {
    Info,
    TimeLoops,
}

pub struct VanishingSound {
    pub cue_id: usize,
    pub name: String,
    pub start_time: Instant,
    pub duration: Duration,
}

pub struct StageEngine {
    pub entries: Vec<audio::CueEntry>,
    pub selected_entry: Option<EntryIndex>,
    pub editing_entry: Option<EntryIndex>,
    pub editing_note_entry: Option<EntryIndex>,
    pub editing_name: String,
    pub audio: audio::PlaybackSystem,
    pub next_cue_id: usize,
    pub vanishing_sounds: HashMap<usize, VanishingSound>,
    pub side_panel_width: f32,
    pub bottom_panel_height: f32,
    pub is_resizing_side: bool,
    pub is_resizing_bottom: bool,
    pub window_size: iced::Size,

    pub dragging_cue_index: Option<usize>,
    pub hovered_cue_index: Option<usize>,
    pub dragging_start_y: f32,
    pub cursor_position: Point,
    pub last_click_time: Option<Instant>,
    pub last_clicked_entry: Option<EntryIndex>,
    pub last_note_click_time: Option<Instant>,
    pub last_note_clicked_entry: Option<EntryIndex>,
    pub suppress_enter_play: bool,
    pub selected_bottom_tab: BottomTab,

    pub waveform_caches: HashMap<usize, canvas::Cache>,
    pub side_waveform_caches: HashMap<usize, canvas::Cache>,

    pub master_volume: f32,

    pub hover_progress: HashMap<usize, f32>,
}

impl Default for StageEngine {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            selected_entry: None,
            editing_entry: None,
            editing_note_entry: None,
            editing_name: String::new(),
            audio: audio::PlaybackSystem::new(),
            next_cue_id: 0,
            vanishing_sounds: HashMap::new(),
            side_panel_width: 250.0,
            bottom_panel_height: 210.0,
            is_resizing_side: false,
            is_resizing_bottom: false,
            window_size: iced::Size::new(1000.0, 800.0),
            dragging_cue_index: None,
            hovered_cue_index: None,
            dragging_start_y: 0.0,
            cursor_position: Point::ORIGIN,
            last_click_time: None,
            last_clicked_entry: None,
            last_note_click_time: None,
            last_note_clicked_entry: None,
            suppress_enter_play: false,
            selected_bottom_tab: BottomTab::TimeLoops,
            waveform_caches: HashMap::new(),
            side_waveform_caches: HashMap::new(),
            master_volume: 1.0,
            hover_progress: HashMap::new(),
        }
    }
}

impl StageEngine {
    pub fn new() -> (Self, Task<Message>) {
        (Self::default(), Task::none())
    }

    // MARK: Accessor helpers
    pub fn get_cue(&self, idx: EntryIndex) -> Option<&audio::Cue> {
        let (entry_idx, inner) = idx;
        match self.entries.get(entry_idx)? {
            audio::CueEntry::Single(cue) => {
                if inner.is_none() {
                    Some(cue)
                } else {
                    None
                }
            }
            audio::CueEntry::Group(group) => {
                let inner_idx = inner?;
                group.cues.get(inner_idx)
            }
        }
    }

    pub fn get_cue_mut(&mut self, idx: EntryIndex) -> Option<&mut audio::Cue> {
        let (entry_idx, inner) = idx;
        match self.entries.get_mut(entry_idx)? {
            audio::CueEntry::Single(cue) => {
                if inner.is_none() {
                    Some(cue)
                } else {
                    None
                }
            }
            audio::CueEntry::Group(group) => {
                let inner_idx = inner?;
                group.cues.get_mut(inner_idx)
            }
        }
    }

    /// Build a flat display list of (EntryIndex, is_group_header) for all visible rows.
    pub fn flat_display_list(&self) -> Vec<(EntryIndex, bool)> {
        let mut list = Vec::new();
        for (i, entry) in self.entries.iter().enumerate() {
            match entry {
                audio::CueEntry::Single(_) => {
                    list.push(((i, None), false));
                }
                audio::CueEntry::Group(group) => {
                    list.push(((i, None), true));
                    if !group.collapsed {
                        for (j, _) in group.cues.iter().enumerate() {
                            list.push(((i, Some(j)), false));
                        }
                    }
                }
            }
        }
        list
    }

    /// Assign sequential numbers to cues (not groups) in display order.
    pub fn cue_numbers(&self) -> HashMap<EntryIndex, usize> {
        let mut map = HashMap::new();
        let mut num = 1;
        for (i, entry) in self.entries.iter().enumerate() {
            match entry {
                audio::CueEntry::Single(_) => {
                    map.insert((i, None), num);
                    num += 1;
                }
                audio::CueEntry::Group(group) => {
                    for (j, _) in group.cues.iter().enumerate() {
                        map.insert((i, Some(j)), num);
                        num += 1;
                    }
                }
            }
        }
        map
    }

    /// Get the next cue (skipping group headers) after the given one in display order.
    fn next_cue_entry(&self, current: EntryIndex) -> Option<EntryIndex> {
        let display = self.flat_display_list();
        let pos = display.iter().position(|(idx, _)| *idx == current)?;
        for i in (pos + 1)..display.len() {
            if !display[i].1 {
                return Some(display[i].0);
            }
        }
        None
    }

    /// Get the previous EntryIndex in display order.
    fn prev_entry(&self, current: EntryIndex) -> Option<EntryIndex> {
        let display = self.flat_display_list();
        let pos = display.iter().position(|(idx, _)| *idx == current)?;
        if pos > 0 {
            Some(display[pos - 1].0)
        } else {
            None
        }
    }

    /// Get the next EntryIndex in display order (including group headers).
    fn next_entry(&self, current: EntryIndex) -> Option<EntryIndex> {
        let display = self.flat_display_list();
        let pos = display.iter().position(|(idx, _)| *idx == current)?;
        if pos + 1 < display.len() {
            Some(display[pos + 1].0)
        } else {
            None
        }
    }

    fn has_any_cues(&self) -> bool {
        self.entries.iter().any(|e| match e {
            audio::CueEntry::Single(_) => true,
            audio::CueEntry::Group(g) => !g.cues.is_empty(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn first_display_entry(&self) -> Option<EntryIndex> {
        let display = self.flat_display_list();
        display.first().map(|(idx, _)| *idx)
    }

    fn last_display_entry(&self) -> Option<EntryIndex> {
        let display = self.flat_display_list();
        display.last().map(|(idx, _)| *idx)
    }

    pub fn find_cue_by_id(&self, cue_id: usize) -> Option<&audio::Cue> {
        for entry in &self.entries {
            match entry {
                audio::CueEntry::Single(cue) => {
                    if cue.id == cue_id {
                        return Some(cue);
                    }
                }
                audio::CueEntry::Group(group) => {
                    for cue in &group.cues {
                        if cue.id == cue_id {
                            return Some(cue);
                        }
                    }
                }
            }
        }
        None
    }

    pub fn all_cue_ids(&self) -> Vec<usize> {
        let mut ids = Vec::new();
        for entry in &self.entries {
            match entry {
                audio::CueEntry::Single(cue) => ids.push(cue.id),
                audio::CueEntry::Group(group) => {
                    ids.push(group.id);
                    for cue in &group.cues {
                        ids.push(cue.id);
                    }
                }
            }
        }
        ids
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::OpenFilePicker => self.handle_open_file_picker(),
            Message::AddCues(paths) => self.handle_add_cues(paths),
            Message::PlayCue(index, advance) => self.handle_play_cue(index, advance),
            Message::StopAll => self.handle_stop_all(),
            Message::StopIndex(idx) => self.handle_stop_index(idx),
            Message::SelectCue(index) => self.handle_select_cue(index),
            Message::RemoveCue(index) => self.handle_remove_cue(index),
            Message::MoveCue(index, up) => self.handle_move_cue(index, up),
            Message::StartRename(index) => self.handle_start_rename(index),
            Message::RenameInput(new_name) => self.handle_rename_input(new_name),
            Message::FinishRename => self.handle_finish_rename(),
            Message::CancelRename => self.handle_cancel_rename(),
            Message::WaveformCreated(id, waveform) => self.handle_waveform_created(id, waveform),
            Message::UpdateCueStart(index, duration) => {
                self.handle_update_cue_start(index, duration)
            }
            Message::UpdateCueEnd(index, duration) => self.handle_update_cue_end(index, duration),
            Message::UpdateCueVolume(index, volume) => self.handle_update_cue_volume(index, volume),
            Message::UpdateCueGain(index, gain) => self.handle_update_cue_gain(index, gain),
            Message::SeekCue(index, position) => self.handle_seek_cue(index, position),
            Message::SeekCueDragging(index, position) => {
                self.handle_seek_cue_dragging(index, position)
            }
            Message::EndSeek(index, position) => self.handle_end_seek(index, position),
            Message::TogglePause(index) => self.handle_toggle_pause(index),
            Message::Tick(now) => self.handle_tick(now),
            Message::ClearAll => self.handle_clear_all(),
            Message::EventOccurred(event, id) => self.handle_event_occurred(event, id),
            Message::SidePanelResized(width) => self.handle_side_panel_resized(width),
            Message::BottomPanelResized(height) => self.handle_bottom_panel_resized(height),
            Message::StartResizingSide => self.handle_start_resizing_side(),
            Message::StartResizingBottom => self.handle_start_resizing_bottom(),
            Message::StopResizing => self.handle_stop_resizing(),
            Message::CueHovered(idx) => self.handle_cue_hovered(idx),
            Message::StartDraggingCue(idx) => self.handle_start_dragging_cue(idx),
            Message::MouseMoved(point) => self.handle_mouse_moved(point),
            Message::CueNoteChanged(index, note) => self.handle_cue_note_changed(index, note),
            Message::NoteClicked(index) => self.handle_note_clicked(index),
            Message::FinishNoteEdit => self.handle_finish_note_edit(),
            Message::SetInfiniteLoop(index, enabled) => {
                self.handle_set_infinite_loop(index, enabled)
            }
            Message::SetLoopCount(index, count) => self.handle_set_loop_count(index, count),
            Message::IncrementLoopCount(index) => self.handle_increment_loop_count(index),
            Message::DecrementLoopCount(index) => self.handle_decrement_loop_count(index),
            Message::SelectBottomTab(tab) => {
                self.selected_bottom_tab = tab;
                Task::none()
            }
            Message::CreateGroup => self.handle_create_group(),
            Message::ToggleGroupCollapse(entry_idx) => self.handle_toggle_group_collapse(entry_idx),
            Message::MoveToGroup(cue_idx, group_entry_idx) => {
                self.handle_move_to_group(cue_idx, group_entry_idx)
            }
            Message::MoveOutOfGroup(group_entry_idx, inner_idx) => {
                self.handle_move_out_of_group(group_entry_idx, inner_idx)
            }
            Message::Deselect => {
                self.selected_entry = None;
                self.editing_entry = None;
                self.editing_note_entry = None;
                Task::none()
            }
        }
    }

    // MARK: Message Handlers

    fn handle_open_file_picker(&mut self) -> Task<Message> {
        Task::perform(
            async move {
                rfd::FileDialog::new()
                    .add_filter("Audio", &["mp3", "wav", "ogg", "flac"])
                    .pick_files()
                    .unwrap_or_default()
            },
            Message::AddCues,
        )
    }

    fn handle_add_cues(&mut self, paths: Vec<PathBuf>) -> Task<Message> {
        let mut tasks = Vec::new();
        for path in paths {
            let id = self.next_cue_id;
            self.next_cue_id += 1;

            let name = path
                .file_stem()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();

            let cue = audio::Cue {
                id,
                name,
                note: String::new(),
                path: path.clone(),
                waveform: None,
                loading_waveform: true,
                duration: Duration::ZERO,
                playhead_pos: Duration::ZERO,
                resume_after_seek: false,
                playhead_active: false,
                start: Duration::ZERO,
                end: None,
                volume: 1.0,
                loop_count: 1,
                infinite_loop: false,
                gain_db: 0.0,
            };

            // If a group is selected, add the cue to that group
            let added_entry_idx: EntryIndex;
            if let Some((entry_idx, _)) = self.selected_entry {
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx) {
                    group.cues.push(cue);
                    added_entry_idx = (entry_idx, Some(group.cues.len() - 1));
                } else {
                    self.entries.push(audio::CueEntry::Single(cue));
                    added_entry_idx = (self.entries.len() - 1, None);
                }
            } else {
                self.entries.push(audio::CueEntry::Single(cue));
                added_entry_idx = (self.entries.len() - 1, None);
            }

            if self.selected_entry.is_none() {
                self.selected_entry = Some(added_entry_idx);
            }

            tasks.push(Task::perform(
                async move {
                    if let Some(waveform) = audio::generate_waveform(path) {
                        Some((id, waveform))
                    } else {
                        None
                    }
                },
                |result| {
                    if let Some((id, waveform)) = result {
                        Message::WaveformCreated(id, waveform)
                    } else {
                        Message::Tick(Instant::now())
                    }
                },
            ));
        }
        Task::batch(tasks)
    }

    fn handle_play_cue(&mut self, index: EntryIndex, advance: bool) -> Task<Message> {
        let Some(cue) = self.get_cue_mut(index) else {
            return Task::none();
        };

        let cue_id = cue.id;
        let path = cue.path.clone();
        let start = cue.start;
        let end = cue.end;
        let playhead_pos = cue.playhead_pos;
        let loop_count = cue.loop_count;
        let infinite_loop = cue.infinite_loop;
        let gain_db = cue.gain_db;
        cue.playhead_active = playhead_pos > Duration::ZERO;

        let volume = self.master_volume * 10f32.powf(gain_db / 20.0);
        let inst_id = self.audio.next_instance_id();
        self.side_waveform_caches
            .insert(inst_id, canvas::Cache::default());
        self.audio.play(
            cue_id,
            &path,
            start + playhead_pos,
            end,
            volume,
            playhead_pos,
            loop_count,
            infinite_loop,
        );

        if advance {
            if let Some(next) = self.next_cue_entry(index) {
                self.selected_entry = Some(next);
            }
        }

        Task::none()
    }

    fn handle_stop_all(&mut self) -> Task<Message> {
        let stopped = self.audio.stop_all();
        for (inst_id, cue_id) in stopped {
            self.add_vanishing_sound(inst_id, cue_id);
        }
        Task::none()
    }

    fn handle_stop_index(&mut self, idx: usize) -> Task<Message> {
        let active = self.audio.active_sounds();
        if let Some((_, inst_id, cue_id, _, _)) = active.get(idx) {
            let inst_id = *inst_id;
            let cue_id = *cue_id;
            if self.audio.stop_index(idx).is_some() {
                self.add_vanishing_sound(inst_id, cue_id);
            }
        }
        Task::none()
    }

    fn handle_select_cue(&mut self, index: EntryIndex) -> Task<Message> {
        self.selected_entry = Some(index);
        if self.editing_note_entry.is_some() && self.editing_note_entry != Some(index) {
            self.editing_note_entry = None;
        }
        if self.editing_entry.is_none() {
            let now = Instant::now();
            let is_double_click = self.last_clicked_entry.is_some_and(|last| last == index)
                && self
                    .last_click_time
                    .is_some_and(|time| now.duration_since(time) < Duration::from_millis(400));

            if is_double_click {
                self.last_click_time = None;
                self.last_clicked_entry = None;
                return self.handle_start_rename(index);
            }

            self.last_click_time = Some(now);
            self.last_clicked_entry = Some(index);
        }
        Task::none()
    }

    fn handle_remove_cue(&mut self, index: EntryIndex) -> Task<Message> {
        let (entry_idx, inner) = index;
        let removed_id: Option<usize>;

        match inner {
            None => {
                if entry_idx < self.entries.len() {
                    let entry = self.entries.remove(entry_idx);
                    match &entry {
                        audio::CueEntry::Single(cue) => {
                            removed_id = Some(cue.id);
                            self.waveform_caches.remove(&cue.id);
                            self.hover_progress.remove(&cue.id);
                        }
                        audio::CueEntry::Group(group) => {
                            removed_id = Some(group.id);
                            self.hover_progress.remove(&group.id);
                            for cue in &group.cues {
                                self.waveform_caches.remove(&cue.id);
                                self.hover_progress.remove(&cue.id);
                            }
                        }
                    }
                } else {
                    removed_id = None;
                }
            }
            Some(inner_idx) => {
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx) {
                    if inner_idx < group.cues.len() {
                        let cue = group.cues.remove(inner_idx);
                        removed_id = Some(cue.id);
                        self.waveform_caches.remove(&cue.id);
                        self.hover_progress.remove(&cue.id);
                    } else {
                        removed_id = None;
                    }
                } else {
                    removed_id = None;
                }
            }
        }

        // Fix selection
        if removed_id.is_some() {
            if self.selected_entry == Some(index) {
                let display = self.flat_display_list();
                if display.is_empty() {
                    self.selected_entry = None;
                } else {
                    let flat_pos = display.len().min(0);
                    self.selected_entry = Some(display[flat_pos].0);
                }
            }
        }
        Task::none()
    }

    fn handle_move_cue(&mut self, index: EntryIndex, up: bool) -> Task<Message> {
        let (entry_idx, inner) = index;
        match inner {
            None => {
                if up && entry_idx > 0 {
                    self.entries.swap(entry_idx, entry_idx - 1);
                    if self.selected_entry == Some(index) {
                        self.selected_entry = Some((entry_idx - 1, None));
                    } else if self.selected_entry == Some((entry_idx - 1, None)) {
                        self.selected_entry = Some((entry_idx, None));
                    }
                } else if !up && entry_idx < self.entries.len() - 1 {
                    self.entries.swap(entry_idx, entry_idx + 1);
                    if self.selected_entry == Some(index) {
                        self.selected_entry = Some((entry_idx + 1, None));
                    } else if self.selected_entry == Some((entry_idx + 1, None)) {
                        self.selected_entry = Some((entry_idx, None));
                    }
                }
            }
            Some(inner_idx) => {
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx) {
                    if up && inner_idx > 0 {
                        group.cues.swap(inner_idx, inner_idx - 1);
                        if self.selected_entry == Some(index) {
                            self.selected_entry = Some((entry_idx, Some(inner_idx - 1)));
                        }
                    } else if !up && inner_idx < group.cues.len() - 1 {
                        group.cues.swap(inner_idx, inner_idx + 1);
                        if self.selected_entry == Some(index) {
                            self.selected_entry = Some((entry_idx, Some(inner_idx + 1)));
                        }
                    }
                }
            }
        }
        Task::none()
    }

    fn handle_start_rename(&mut self, index: EntryIndex) -> Task<Message> {
        let (entry_idx, inner) = index;
        match inner {
            None => match self.entries.get(entry_idx) {
                Some(audio::CueEntry::Single(cue)) => {
                    self.editing_entry = Some(index);
                    self.editing_name = cue.name.clone();
                }
                Some(audio::CueEntry::Group(group)) => {
                    self.editing_entry = Some(index);
                    self.editing_name = group.name.clone();
                }
                None => {}
            },
            Some(inner_idx) => {
                if let Some(audio::CueEntry::Group(group)) = self.entries.get(entry_idx) {
                    if let Some(cue) = group.cues.get(inner_idx) {
                        self.editing_entry = Some(index);
                        self.editing_name = cue.name.clone();
                    }
                }
            }
        }
        Task::none()
    }

    fn handle_rename_input(&mut self, new_name: String) -> Task<Message> {
        self.editing_name = new_name;
        Task::none()
    }

    fn handle_finish_rename(&mut self) -> Task<Message> {
        if let Some(index) = self.editing_entry {
            if !self.editing_name.trim().is_empty() {
                let (entry_idx, inner) = index;
                match inner {
                    None => match self.entries.get_mut(entry_idx) {
                        Some(audio::CueEntry::Single(cue)) => {
                            cue.name = self.editing_name.clone();
                        }
                        Some(audio::CueEntry::Group(group)) => {
                            group.name = self.editing_name.clone();
                        }
                        None => {}
                    },
                    Some(inner_idx) => {
                        if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx)
                        {
                            if let Some(cue) = group.cues.get_mut(inner_idx) {
                                cue.name = self.editing_name.clone();
                            }
                        }
                    }
                }
            }
            self.editing_entry = None;
            self.suppress_enter_play = true;
        }
        Task::none()
    }

    fn handle_cancel_rename(&mut self) -> Task<Message> {
        self.editing_entry = None;
        Task::none()
    }

    fn handle_update_cue_start(&mut self, index: EntryIndex, duration: Duration) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.start = duration;
        }
        Task::none()
    }

    fn handle_update_cue_end(&mut self, index: EntryIndex, duration: Duration) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.end = Some(duration);
        }
        Task::none()
    }

    fn handle_waveform_created(
        &mut self,
        id: usize,
        waveform: audio::WaveformData,
    ) -> Task<Message> {
        for entry in &mut self.entries {
            match entry {
                audio::CueEntry::Single(cue) => {
                    if cue.id == id {
                        cue.duration = waveform.duration;
                        cue.waveform = Some(waveform);
                        cue.loading_waveform = false;
                        self.waveform_caches.insert(id, canvas::Cache::default());
                        self.side_waveform_caches
                            .insert(id, canvas::Cache::default());
                        return Task::none();
                    }
                }
                audio::CueEntry::Group(group) => {
                    for cue in &mut group.cues {
                        if cue.id == id {
                            cue.duration = waveform.duration;
                            cue.waveform = Some(waveform);
                            cue.loading_waveform = false;
                            self.waveform_caches.insert(id, canvas::Cache::default());
                            self.side_waveform_caches
                                .insert(id, canvas::Cache::default());
                            return Task::none();
                        }
                    }
                }
            }
        }
        Task::none()
    }

    fn handle_update_cue_volume(&mut self, _index: EntryIndex, volume: f32) -> Task<Message> {
        self.master_volume = volume;
        self.audio.set_master_volume(volume);
        Task::none()
    }

    fn handle_update_cue_gain(&mut self, index: EntryIndex, gain: f32) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.gain_db = gain;
        }
        Task::none()
    }

    fn handle_seek_cue(&mut self, index: EntryIndex, position: Duration) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.playhead_pos = position;
            cue.playhead_active = position > Duration::ZERO;
            let cue_id = cue.id;
            let path = cue.path.clone();
            let start = cue.start;
            let end = cue.end;
            let gain_db = cue.gain_db;
            let volume = self.master_volume * 10f32.powf(gain_db / 20.0);
            self.audio.seek(cue_id, &path, start, end, volume, position);
        }
        Task::none()
    }

    fn handle_seek_cue_dragging(&mut self, index: EntryIndex, position: Duration) -> Task<Message> {
        let cue_data = self.get_cue_mut(index).map(|cue| {
            cue.playhead_pos = position;
            cue.playhead_active = true;
            let already_pausing = cue.resume_after_seek;
            let cue_id = cue.id;
            let path = cue.path.clone();
            let start = cue.start;
            let end = cue.end;
            let gain_db = cue.gain_db;
            (cue_id, path, start, end, already_pausing, gain_db)
        });
        if let Some((cue_id, path, start, end, already_pausing, gain_db)) = cue_data {
            if !already_pausing {
                let resumed = self.audio.set_paused_by_cue(cue_id, true);
                if let Some(cue) = self.get_cue_mut(index) {
                    cue.resume_after_seek = resumed;
                }
            }
            let volume = self.master_volume * 10f32.powf(gain_db / 20.0);
            self.audio.seek(cue_id, &path, start, end, volume, position);
        }
        Task::none()
    }

    fn handle_end_seek(&mut self, index: EntryIndex, position: Duration) -> Task<Message> {
        let cue_data = self.get_cue_mut(index).map(|cue| {
            cue.playhead_pos = position;
            cue.playhead_active = true;
            let cue_id = cue.id;
            let path = cue.path.clone();
            let start = cue.start;
            let end = cue.end;
            let resume = cue.resume_after_seek;
            let gain_db = cue.gain_db;
            cue.resume_after_seek = false;
            (cue_id, path, start, end, resume, gain_db)
        });
        if let Some((cue_id, path, start, end, resume, gain_db)) = cue_data {
            let volume = self.master_volume * 10f32.powf(gain_db / 20.0);
            self.audio.seek(cue_id, &path, start, end, volume, position);
            if resume {
                self.audio.set_paused_by_cue(cue_id, false);
            }
        }
        Task::none()
    }

    fn handle_toggle_pause(&mut self, index: usize) -> Task<Message> {
        self.audio.toggle_pause(index);
        Task::none()
    }

    fn handle_tick(&mut self, _now: Instant) -> Task<Message> {
        let finished = self.audio.cleanup();
        for (inst_id, cue_id) in finished {
            self.add_vanishing_sound(inst_id, cue_id);
        }

        // Clean up expired vanishing sound animations
        let expired: Vec<usize> = self
            .vanishing_sounds
            .iter()
            .filter(|(_, v)| v.start_time.elapsed() >= Duration::from_millis(600))
            .map(|(inst_id, _)| *inst_id)
            .collect();
        for inst_id in &expired {
            self.side_waveform_caches.remove(inst_id);
        }
        self.vanishing_sounds
            .retain(|_, v| v.start_time.elapsed() < Duration::from_millis(600));

        // Update hover animations
        let display = self.flat_display_list();
        for (flat_idx, (entry_idx, _)) in display.iter().enumerate() {
            let entry_id = match &self.entries[entry_idx.0] {
                audio::CueEntry::Single(cue) => cue.id,
                audio::CueEntry::Group(group) => {
                    if let Some(inner) = entry_idx.1 {
                        group.cues[inner].id
                    } else {
                        group.id
                    }
                }
            };
            let is_hovered = self.hovered_cue_index == Some(flat_idx);
            let is_dragging = self.dragging_cue_index == Some(flat_idx);

            let target = if is_hovered || is_dragging { 1.0 } else { 0.0 };
            let current = self.hover_progress.entry(entry_id).or_insert(0.0);
            if (*current - target).abs() > 0.01 {
                *current += (target - *current) * 0.2;
            } else {
                *current = target;
            }
        }

        Task::none()
    }

    fn handle_clear_all(&mut self) -> Task<Message> {
        let stopped = self.audio.stop_all();
        for (inst_id, cue_id) in stopped {
            self.add_vanishing_sound(inst_id, cue_id);
        }
        self.entries.clear();
        self.waveform_caches.clear();
        self.side_waveform_caches.clear();
        self.hover_progress.clear();
        self.selected_entry = None;
        Task::none()
    }

    fn handle_event_occurred(
        &mut self,
        event: Event,
        _window_id: iced::window::Id,
    ) -> Task<Message> {
        match event {
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => match key {
                keyboard::Key::Named(keyboard::key::Named::Space) => {
                    if self.editing_entry.is_none() && self.editing_note_entry.is_none() {
                        if let Some(index) = self.selected_entry {
                            if self.get_cue(index).is_some() {
                                return self.handle_play_cue(index, true);
                            }
                        }
                    }
                }
                keyboard::Key::Named(keyboard::key::Named::Enter) => {
                    if self.suppress_enter_play {
                        self.suppress_enter_play = false;
                        return Task::none();
                    }
                    if self.editing_note_entry.is_some() {
                        self.editing_note_entry = None;
                        self.suppress_enter_play = true;
                        return Task::none();
                    }
                    if self.editing_entry.is_none() {
                        if let Some(index) = self.selected_entry {
                            if self.get_cue(index).is_some() {
                                return self.handle_play_cue(index, false);
                            }
                        }
                    }
                }
                keyboard::Key::Named(keyboard::key::Named::Escape) => {
                    if self.editing_entry.is_some() {
                        self.editing_entry = None;
                    } else if self.editing_note_entry.is_some() {
                        self.editing_note_entry = None;
                    } else {
                        if let Some(index) = self.selected_entry {
                            if let Some(cue) = self.get_cue_mut(index) {
                                cue.playhead_pos = Duration::ZERO;
                                cue.playhead_active = false;
                                cue.resume_after_seek = false;
                            }
                        }
                        return self.handle_stop_all();
                    }
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowUp) => {
                    if self.editing_entry.is_none() && !self.entries.is_empty() {
                        if let Some(current) = self.selected_entry {
                            if let Some(prev) = self.prev_entry(current) {
                                self.selected_entry = Some(prev);
                            } else {
                                self.selected_entry = self.last_display_entry();
                            }
                        } else {
                            self.selected_entry = self.first_display_entry();
                        }
                    }
                }
                keyboard::Key::Named(keyboard::key::Named::ArrowDown) => {
                    if self.editing_entry.is_none() && !self.entries.is_empty() {
                        if let Some(current) = self.selected_entry {
                            if let Some(next) = self.next_entry(current) {
                                self.selected_entry = Some(next);
                            } else {
                                self.selected_entry = self.first_display_entry();
                            }
                        } else {
                            self.selected_entry = self.first_display_entry();
                        }
                    }
                }
                keyboard::Key::Named(keyboard::key::Named::Delete) => {
                    if self.editing_entry.is_none() && self.editing_note_entry.is_none() {
                        if let Some(index) = self.selected_entry {
                            return self.handle_remove_cue(index);
                        }
                    }
                }
                keyboard::Key::Character(c) if c == "p" || c == "P" => {
                    if self.editing_entry.is_none() {
                        if let Some(idx) = self.selected_entry {
                            if let Some(cue) = self.get_cue(idx) {
                                let cue_id = cue.id;
                                let active = self.audio.active_sounds();
                                if let Some((sound_idx, _, _, _, _)) = active
                                    .iter()
                                    .rev()
                                    .find(|(_, _, c_id, _, _)| *c_id == cue_id)
                                {
                                    return self.handle_toggle_pause(*sound_idx);
                                }
                            }
                        }
                    }
                }
                _ => {}
            },
            Event::Mouse(mouse::Event::CursorMoved { position }) => {
                self.cursor_position = position;

                if self.is_resizing_side {
                    self.side_panel_width =
                        (self.window_size.width - position.x).clamp(150.0, 500.0);
                    for cache in self.side_waveform_caches.values_mut() {
                        cache.clear();
                    }
                } else if self.is_resizing_bottom {
                    self.bottom_panel_height =
                        (self.window_size.height - position.y).clamp(80.0, 600.0);
                    for cache in self.waveform_caches.values_mut() {
                        cache.clear();
                    }
                } else if let Some(flat_idx) = self.dragging_cue_index {
                    let dy = position.y - self.dragging_start_y;
                    let row_height = 28.0;
                    let threshold = row_height * 0.5;

                    let display = self.flat_display_list();
                    let current = display[flat_idx].0;
                    let is_group_header = display[flat_idx].1;

                    // Don't allow dragging group headers (they move with top-level swap)
                    if is_group_header {
                        if dy > threshold {
                            let mut next_flat = flat_idx + 1;
                            while next_flat < display.len() && display[next_flat].0.1.is_some() {
                                next_flat += 1;
                            }
                            if next_flat < display.len() {
                                let next = display[next_flat].0;
                                if next.1.is_none() {
                                    let rows_jumped = next_flat - flat_idx;
                                    self.entries.swap(current.0, next.0);
                                    self.dragging_cue_index = Some(next_flat);
                                    self.dragging_start_y += row_height * rows_jumped as f32;
                                    if self.selected_entry == Some(current) {
                                        self.selected_entry = Some((next.0, None));
                                    }
                                }
                            }
                        } else if dy < -threshold && flat_idx > 0 {
                            let mut prev_flat = flat_idx - 1;
                            while prev_flat > 0 && display[prev_flat].0.1.is_some() {
                                prev_flat -= 1;
                            }
                            let prev = display[prev_flat].0;
                            if prev.1.is_none() {
                                let rows_jumped = flat_idx - prev_flat;
                                self.entries.swap(current.0, prev.0);
                                self.dragging_cue_index = Some(prev_flat);
                                self.dragging_start_y -= row_height * rows_jumped as f32;
                                if self.selected_entry == Some(current) {
                                    self.selected_entry = Some((prev.0, None));
                                }
                            }
                        }
                    } else {
                        // Dragging a cue
                        let moving_down = dy > threshold && flat_idx + 1 < display.len();
                        let moving_up = dy < -threshold && flat_idx > 0;

                        if moving_down {
                            let target_flat = flat_idx + 1;
                            let target = display[target_flat].0;
                            let target_is_header = display[target_flat].1;

                            if target_is_header {
                                // Cue is hitting a group header from above.
                                let group_entry_idx = target.0;
                                let group_collapsed = matches!(
                                    self.entries.get(group_entry_idx),
                                    Some(audio::CueEntry::Group(g)) if g.collapsed
                                );

                                if current.1.is_none() && group_collapsed {
                                    // Top-level cue, collapsed group: swap past the group
                                    if current.0 < self.entries.len()
                                        && group_entry_idx < self.entries.len()
                                    {
                                        self.entries.swap(current.0, group_entry_idx);
                                        self.dragging_cue_index = Some(target_flat);
                                        self.dragging_start_y += row_height;
                                        if self.selected_entry == Some(current) {
                                            self.selected_entry = Some((group_entry_idx, None));
                                        }
                                    }
                                } else if current.1.is_none() && !group_collapsed {
                                    // Top-level cue, expanded group: insert into group at top
                                    let moved =
                                        self.move_cue_flat(current, (group_entry_idx, Some(0)));
                                    if moved {
                                        self.dragging_cue_index = None;
                                    }
                                } else {
                                    // In-group cue hitting the next group header = move out of group
                                    let insert_pos = if group_collapsed {
                                        target.0 + 1
                                    } else {
                                        target.0
                                    };
                                    let moved = self.move_cue_flat(current, (insert_pos, None));
                                    if moved {
                                        self.dragging_cue_index = None;
                                    }
                                }
                            } else {
                                let moved = self.move_cue_flat(current, target);
                                if moved {
                                    if current.1.is_some() != target.1.is_some()
                                        || (current.1.is_some()
                                            && target.1.is_some()
                                            && current.0 != target.0)
                                    {
                                        self.dragging_cue_index = None;
                                    } else {
                                        self.dragging_cue_index = Some(target_flat);
                                        self.dragging_start_y += row_height;
                                    }
                                }
                            }
                        } else if moving_up {
                            let target_flat = flat_idx - 1;
                            let target = display[target_flat].0;
                            let target_is_header = display[target_flat].1;

                            if target_is_header {
                                // Cue is hitting a group header from below.
                                let group_entry_idx = target.0;
                                let group_collapsed = matches!(
                                    self.entries.get(group_entry_idx),
                                    Some(audio::CueEntry::Group(g)) if g.collapsed
                                );

                                if current.1.is_none() && group_collapsed {
                                    // Top-level cue, collapsed group: swap past the group
                                    if current.0 < self.entries.len()
                                        && group_entry_idx < self.entries.len()
                                    {
                                        self.entries.swap(current.0, group_entry_idx);
                                        self.dragging_cue_index = Some(target_flat);
                                        self.dragging_start_y -= row_height;
                                        if self.selected_entry == Some(current) {
                                            self.selected_entry = Some((group_entry_idx, None));
                                        }
                                    }
                                } else if current.1.is_none() && !group_collapsed {
                                    // Top-level cue, expanded group: insert into group at bottom
                                    let group_len = match self.entries.get(group_entry_idx) {
                                        Some(audio::CueEntry::Group(g)) => g.cues.len(),
                                        _ => 0,
                                    };
                                    let moved = self
                                        .move_cue_flat(current, (group_entry_idx, Some(group_len)));
                                    if moved {
                                        self.dragging_cue_index = None;
                                    }
                                } else {
                                    // In-group cue hitting own group header = move out, place before group
                                    let moved = self.move_cue_flat(current, (current.0, None));
                                    if moved {
                                        self.dragging_cue_index = None;
                                    }
                                }
                            } else {
                                let moved = self.move_cue_flat(current, target);
                                if moved {
                                    if current.1.is_some() != target.1.is_some()
                                        || (current.1.is_some()
                                            && target.1.is_some()
                                            && current.0 != target.0)
                                    {
                                        // Cross-boundary move (changed nesting level or group): release drag
                                        self.dragging_cue_index = None;
                                    } else {
                                        self.dragging_cue_index = Some(target_flat);
                                        self.dragging_start_y -= row_height;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                self.is_resizing_side = false;
                self.is_resizing_bottom = false;
                self.dragging_cue_index = None;
            }
            Event::Window(iced::window::Event::Resized(size)) => {
                self.window_size = size;
                for cache in self.waveform_caches.values_mut() {
                    cache.clear();
                }
                for cache in self.side_waveform_caches.values_mut() {
                    cache.clear();
                }
            }
            Event::Window(iced::window::Event::FileDropped(path)) => {
                if path.is_file() {
                    let ext = path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or_default()
                        .to_lowercase();
                    if ["mp3", "wav", "ogg", "flac"].contains(&ext.as_str()) {
                        return self.handle_add_cues(vec![path]);
                    }
                }
            }
            _ => {}
        }
        Task::none()
    }

    fn handle_side_panel_resized(&mut self, width: f32) -> Task<Message> {
        self.side_panel_width = width.clamp(150.0, 500.0);
        Task::none()
    }

    fn handle_bottom_panel_resized(&mut self, height: f32) -> Task<Message> {
        self.bottom_panel_height = height.clamp(80.0, 600.0);
        Task::none()
    }

    fn handle_start_resizing_side(&mut self) -> Task<Message> {
        self.is_resizing_side = true;
        Task::none()
    }

    fn handle_start_resizing_bottom(&mut self) -> Task<Message> {
        self.is_resizing_bottom = true;
        Task::none()
    }

    fn handle_stop_resizing(&mut self) -> Task<Message> {
        self.is_resizing_side = false;
        self.is_resizing_bottom = false;
        Task::none()
    }

    fn handle_cue_hovered(&mut self, idx: Option<usize>) -> Task<Message> {
        self.hovered_cue_index = idx;
        Task::none()
    }

    fn handle_start_dragging_cue(&mut self, idx: usize) -> Task<Message> {
        self.dragging_cue_index = Some(idx);
        self.dragging_start_y = self.cursor_position.y;
        Task::none()
    }

    fn handle_mouse_moved(&mut self, point: Point) -> Task<Message> {
        self.cursor_position = point;
        Task::none()
    }

    fn handle_cue_note_changed(&mut self, index: EntryIndex, note: String) -> Task<Message> {
        let (entry_idx, inner) = index;
        match inner {
            None => match self.entries.get_mut(entry_idx) {
                Some(audio::CueEntry::Single(cue)) => {
                    cue.note = note;
                }
                Some(audio::CueEntry::Group(group)) => {
                    group.note = note;
                }
                None => {}
            },
            Some(inner_idx) => {
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx) {
                    if let Some(cue) = group.cues.get_mut(inner_idx) {
                        cue.note = note;
                    }
                }
            }
        }
        Task::none()
    }

    fn handle_set_infinite_loop(&mut self, index: EntryIndex, enabled: bool) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.infinite_loop = enabled;
        }
        Task::none()
    }

    fn handle_set_loop_count(&mut self, index: EntryIndex, count: u32) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.loop_count = count;
        }
        Task::none()
    }

    fn handle_increment_loop_count(&mut self, index: EntryIndex) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            cue.loop_count = cue.loop_count.saturating_add(1);
        }
        Task::none()
    }

    fn handle_decrement_loop_count(&mut self, index: EntryIndex) -> Task<Message> {
        if let Some(cue) = self.get_cue_mut(index) {
            if cue.loop_count > 1 {
                cue.loop_count -= 1;
            }
        }
        Task::none()
    }

    fn handle_note_clicked(&mut self, index: EntryIndex) -> Task<Message> {
        self.selected_entry = Some(index);

        let now = Instant::now();
        let is_double_click = self
            .last_note_clicked_entry
            .is_some_and(|last| last == index)
            && self
                .last_note_click_time
                .is_some_and(|time| now.duration_since(time) < Duration::from_millis(400));

        if is_double_click {
            self.last_note_click_time = None;
            self.last_note_clicked_entry = None;
            self.editing_note_entry = Some(index);
            return Task::none();
        }

        self.last_note_click_time = Some(now);
        self.last_note_clicked_entry = Some(index);
        Task::none()
    }

    fn handle_finish_note_edit(&mut self) -> Task<Message> {
        if self.editing_note_entry.is_some() {
            self.editing_note_entry = None;
            self.suppress_enter_play = true;
        }
        Task::none()
    }

    // MARK: Group Handlers

    fn handle_create_group(&mut self) -> Task<Message> {
        let id = self.next_cue_id;
        self.next_cue_id += 1;

        let group = audio::CueGroup {
            id,
            name: "New Group".to_string(),
            note: String::new(),
            cues: Vec::new(),
            collapsed: false,
        };

        self.entries.push(audio::CueEntry::Group(group));
        let entry_idx = self.entries.len() - 1;
        self.selected_entry = Some((entry_idx, None));

        // Start renaming immediately
        self.editing_entry = Some((entry_idx, None));
        self.editing_name = "New Group".to_string();

        Task::none()
    }

    fn handle_toggle_group_collapse(&mut self, entry_idx: usize) -> Task<Message> {
        if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(entry_idx) {
            group.collapsed = !group.collapsed;
        }
        Task::none()
    }

    fn handle_move_to_group(
        &mut self,
        cue_idx: EntryIndex,
        group_entry_idx: usize,
    ) -> Task<Message> {
        let (entry_idx, inner) = cue_idx;
        // Only move single top-level cues into groups
        if inner.is_some() || entry_idx == group_entry_idx {
            return Task::none();
        }
        if let Some(audio::CueEntry::Single(_)) = self.entries.get(entry_idx) {
            let entry = self.entries.remove(entry_idx);
            if let audio::CueEntry::Single(cue) = entry {
                // Adjust group_entry_idx if it shifted due to removal
                let adjusted_group_idx = if group_entry_idx > entry_idx {
                    group_entry_idx - 1
                } else {
                    group_entry_idx
                };
                if let Some(audio::CueEntry::Group(group)) =
                    self.entries.get_mut(adjusted_group_idx)
                {
                    group.cues.push(cue);
                    let inner_idx = group.cues.len() - 1;
                    self.selected_entry = Some((adjusted_group_idx, Some(inner_idx)));
                }
            }
        }
        Task::none()
    }

    fn handle_move_out_of_group(
        &mut self,
        group_entry_idx: usize,
        inner_idx: usize,
    ) -> Task<Message> {
        let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(group_entry_idx) else {
            return Task::none();
        };
        if inner_idx < group.cues.len() {
            let cue = group.cues.remove(inner_idx);
            let insert_pos = group_entry_idx + 1;
            self.entries
                .insert(insert_pos, audio::CueEntry::Single(cue));
            self.selected_entry = Some((insert_pos, None));
        }
        Task::none()
    }

    // MARK: Helper Methods

    /// Move a cue from `src` to `dst` in the flat display list.
    fn move_cue_flat(&mut self, src: EntryIndex, dst: EntryIndex) -> bool {
        match (src.1, dst.1) {
            (None, None) => {
                // Both top-level: simple swap
                if src.0 < self.entries.len() && dst.0 < self.entries.len() {
                    self.entries.swap(src.0, dst.0);
                    if self.selected_entry == Some(src) {
                        self.selected_entry = Some(dst);
                    }
                    true
                } else {
                    false
                }
            }
            (Some(a), Some(b)) if src.0 == dst.0 => {
                // Both in the same group: swap within group
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(src.0) {
                    if a < group.cues.len() && b < group.cues.len() {
                        group.cues.swap(a, b);
                        if self.selected_entry == Some(src) {
                            self.selected_entry = Some(dst);
                        }
                        return true;
                    }
                }
                false
            }
            (None, Some(inner)) => {
                // Top-level cue moving into a group
                if !matches!(self.entries.get(src.0), Some(audio::CueEntry::Single(_))) {
                    return false;
                }
                let entry = self.entries.remove(src.0);
                let audio::CueEntry::Single(cue) = entry else {
                    return false;
                };
                let group_idx = if dst.0 > src.0 { dst.0 - 1 } else { dst.0 };
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(group_idx) {
                    let insert_at = inner.min(group.cues.len());
                    group.cues.insert(insert_at, cue);
                    self.selected_entry = Some((group_idx, Some(insert_at)));
                    true
                } else {
                    // Put it back
                    self.entries.insert(src.0, audio::CueEntry::Single(cue));
                    false
                }
            }
            (Some(inner), None) => {
                // In-group cue moving to top-level
                if let Some(audio::CueEntry::Group(group)) = self.entries.get_mut(src.0) {
                    if inner < group.cues.len() {
                        let cue = group.cues.remove(inner);
                        let insert_at = if dst.0 > src.0 { dst.0 } else { dst.0 };
                        let insert_at = insert_at.min(self.entries.len());
                        self.entries.insert(insert_at, audio::CueEntry::Single(cue));
                        self.selected_entry = Some((insert_at, None));
                        return true;
                    }
                }
                false
            }
            (Some(src_inner), Some(dst_inner)) => {
                // Between different groups
                if let Some(audio::CueEntry::Group(src_group)) = self.entries.get_mut(src.0) {
                    if src_inner < src_group.cues.len() {
                        let cue = src_group.cues.remove(src_inner);
                        if let Some(audio::CueEntry::Group(dst_group)) = self.entries.get_mut(dst.0)
                        {
                            let insert_at = dst_inner.min(dst_group.cues.len());
                            dst_group.cues.insert(insert_at, cue);
                            self.selected_entry = Some((dst.0, Some(insert_at)));
                            return true;
                        }
                        // Put it back if dst group not found
                        if let Some(audio::CueEntry::Group(src_group)) = self.entries.get_mut(src.0)
                        {
                            src_group.cues.insert(src_inner, cue);
                        }
                    }
                }
                false
            }
        }
    }

    fn add_vanishing_sound(&mut self, _inst_id: usize, cue_id: usize) {
        let mut found = None;
        for entry in &self.entries {
            match entry {
                audio::CueEntry::Single(cue) => {
                    if cue.id == cue_id {
                        found = Some((cue.name.clone(), cue.duration));
                        break;
                    }
                }
                audio::CueEntry::Group(group) => {
                    for cue in &group.cues {
                        if cue.id == cue_id {
                            found = Some((cue.name.clone(), cue.duration));
                            break;
                        }
                    }
                    if found.is_some() {
                        break;
                    }
                }
            }
        }
        let Some((name, duration)) = found else {
            return;
        };

        self.vanishing_sounds.insert(
            _inst_id,
            VanishingSound {
                cue_id,
                name,
                start_time: Instant::now(),
                duration,
            },
        );
    }

    pub fn view(&self) -> Element<Message> {
        let central = ui::central_panel::render(self);
        let side = ui::side_panel::render(self);
        let bottom = ui::bottom_panel::render(self);

        // Main layout
        let content = container(
            column![
                row![
                    container(central).width(Length::Fill).height(Length::Fill),
                    container(side)
                        .width(Length::Fixed(self.side_panel_width))
                        .height(Length::Fill),
                ]
                .height(Length::Fill)
                .spacing(1),
                container(bottom)
                    .height(Length::Fixed(self.bottom_panel_height))
                    .width(Length::Fill),
            ]
            .spacing(1),
        )
        .style(|_theme| container::Style {
            background: Some(iced::Background::Color(iced::Color::from_rgb(
                0.24, 0.24, 0.24,
            ))),
            ..Default::default()
        })
        .width(Length::Fill)
        .height(Length::Fill);

        let top_panel_height = (self.window_size.height - self.bottom_panel_height - 1.0).max(0.0);
        let main_layout = stack![
            content,
            container(row![
                Space::new().width(Length::Fill),
                mouse_area(container(Space::new()).width(10.0).height(Length::Fill))
                    .on_press(Message::StartResizingSide)
                    .interaction(mouse::Interaction::ResizingHorizontally),
                Space::new().width(self.side_panel_width - 5.0),
            ])
            .height(Length::Fixed(top_panel_height)),
            column![
                Space::new().height(Length::Fill),
                mouse_area(container(Space::new()).width(Length::Fill).height(10.0))
                    .on_press(Message::StartResizingBottom)
                    .interaction(mouse::Interaction::ResizingVertically),
                Space::new().height(self.bottom_panel_height - 5.0),
            ],
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        let interaction = if self.is_resizing_side {
            mouse::Interaction::ResizingHorizontally
        } else if self.is_resizing_bottom {
            mouse::Interaction::ResizingVertically
        } else if cfg!(target_os = "windows") {
            mouse::Interaction::default()
        } else if self.dragging_cue_index.is_some() {
            mouse::Interaction::Grabbing
        } else if self.hovered_cue_index.is_some() {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::default()
        };

        container(mouse_area(main_layout).interaction(interaction))
            .style(|_theme| container::Style {
                background: Some(iced::Background::Color(iced::Color::from_rgb(
                    0.12, 0.12, 0.12,
                ))),
                ..Default::default()
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![iced::event::listen_with(|event, _status, id| match event {
            Event::Keyboard(_)
            | Event::Mouse(_)
            | Event::Window(iced::window::Event::Resized(_))
            | Event::Window(iced::window::Event::FileDropped(_))
            | Event::Window(iced::window::Event::FileHovered(_)) => {
                Some(Message::EventOccurred(event, id))
            }
            _ => None,
        })];

        let is_playing = !self.audio.active_sounds().is_empty();
        let is_vanishing = !self.vanishing_sounds.is_empty();
        let is_hovering = self.hovered_cue_index.is_some() || self.dragging_cue_index.is_some();
        let is_hover_active = self.hover_progress.values().any(|&p| p > 0.0 && p < 1.0);

        if is_playing || is_vanishing || is_hovering || is_hover_active {
            subs.push(time::every(Duration::from_millis(16)).map(Message::Tick));
        }

        Subscription::batch(subs)
    }
}
