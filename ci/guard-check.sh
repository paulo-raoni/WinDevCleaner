#!/usr/bin/env bash
# Guard check: shows that every correctness test fails when its guarding line is removed.
#
# Each guarding line in the product code sits between `GUARD-BEGIN(name)` and
# `GUARD-END(name)` comments. For every guard this script deletes those lines, rebuilds,
# runs the tests that depend on the guard, and requires each of them to fail at a guarded
# assertion (a panic starting with "GUARD-CHECK failed"), not at an unrelated one. It first
# runs every listed test on the unchanged code, where all must pass.
#
# Writes a Markdown table to $REPORT. Exits non-zero if a guard survives (a test still
# passes without it), a mutant does not compile, or a baseline test fails.
#
# PART=2 PARTS=3 handles only the second of three parts of the guards; neither set, all of
# them. `--check-parts 3` only proves that three parts hold every row exactly once and no guard
# twice, and builds nothing (ci/guard-parts-test.sh shows that proof failing).
set -u
cd "$(dirname "${BASH_SOURCE[0]}")/.."

PROFILE="${PROFILE:-ci-test}"
REPORT="${REPORT:-ci-out/guard-check.md}"
LOGS="${LOGS:-ci-out/guard-logs}"

# guard | package | test target (lib for the library's unit tests, bin for the executable's) | test name
CASES=(
  "hardlink-dedup|wdc-core|fixtures|hard_link_with_both_names_inside_the_root_counts_once"
  "hardlink-dedup|wdc-core|fixtures|hard_link_with_a_name_outside_the_root_counts_once_and_reports_both_names"
  "hardlink-dedup|wdc-core|fixtures|hard_link_names_in_sibling_folders_count_once_with_4_jobs"
  "hardlink-dedup|wdc-core|fixtures|hard_link_with_a_name_outside_the_root_counts_once_with_4_jobs"
  "large-file-recheck|wdc-core|fixtures|hard_link_with_a_name_outside_the_root_counts_once_and_reports_both_names"
  "large-file-recheck|wdc-core|fixtures|stale_size_in_another_names_directory_entry_is_corrected"
  "no-follow-links|wdc-core|fixtures|junctions_and_symbolic_links_are_recorded_and_never_followed"
  "root-link|wdc-core|fixtures|a_root_that_is_a_junction_is_recorded_and_not_followed"
  "size-on-disk|wdc-core|fixtures|a_plain_file_counts_its_allocation_not_its_length"
  "size-on-disk|wdc-core|fixtures|sparse_files_count_their_allocation"
  "size-on-disk|wdc-core|fixtures|compressed_files_count_their_compressed_allocation"
  "placeholder-zero|wdc-core|fixtures|offline_files_count_zero_and_are_never_opened"
  "background-mode|wdc-cli|million|a_million_files_stay_under_the_memory_and_time_limits_in_background_mode"
  "pause-gate|wdc-core|pipe|a_paused_agents_calls_wait_until_resumed"
  "pause-client-gone|wdc-core|lib|link::pause_tests::a_paused_session_ends_when_its_client_leaves_and_another_can_attach"
  "pause-client-gone|wdc-core|lib|link::pause_tests::a_resume_right_after_the_client_left_runs_nothing"
  "pause-client-gone|wdc-core|pipe|a_paused_agents_session_ends_when_it_leaves"
  "mcp-leaves-call|wdc-cli|bin|mcp::tests::served::input_that_ends_while_a_call_waits_at_the_pause_ends_the_server"
  "mcp-leaves-call|wdc-cli|bin|mcp::tests::served::input_that_ends_while_a_call_waits_at_the_pause_ends_the_server_after_a_handshake"
  "mcp-runtime-left|wdc-cli|bin|mcp::tests::served::the_runtime_ends_while_a_call_still_waits_at_the_pause"
  "mcp-leaving-refuses|wdc-cli|bin|mcp::tests::a_leaving_server_sends_no_call_to_the_app"
  "mcp-call-left-app|wdc-cli|bin|mcp::tests::served::after_an_answered_call_the_end_of_input_says_goodbye_to_the_app"
  "pause-queue-limit|wdc-core|lib|link::pause_tests::too_many_lines_during_a_pause_end_the_session"
  "pause-last-look|wdc-core|lib|link::pause_tests::a_disconnect_during_the_last_look_runs_nothing_and_a_paused_wait_does_not_spin"
  "link-disconnect-first|wdc-core|lib|link::pause_tests::a_disconnect_with_lines_queued_runs_none_of_them"
  "pipe-dacl|wdc-core|pipe|another_user_cannot_open_the_pipe"
  "activity-mirror|wdc-app|mcp_mirror|an_mcp_client_drives_a_scan_and_the_app_mirrors_it_live"
  "mcp-app-field|wdc-cli|mcp_headless|headless_results_and_instructions_say_nobody_is_watching"
  "mcp-app-field|wdc-app|mcp_mirror|a_disconnected_agent_gets_errors_and_never_headless_results"
  "mcp-upgrade|wdc-app|mcp_mirror|an_app_opened_after_the_client_started_gets_the_next_call"
  "mcp-first-request|wdc-cli|mcp_current|a_current_client_may_call_without_discovering_first"
  "mcp-chosen-once|wdc-cli|mcp_current|a_current_clients_scan_is_kept_for_its_next_call"
  "diff-new|wdc-cli|growth|diff_reports_new_grown_and_removed_folders_between_two_scans"
  "diff-grown|wdc-cli|growth|diff_reports_new_grown_and_removed_folders_between_two_scans"
  "snapshot-retention|wdc-cli|growth|snapshot_retention_keeps_only_the_last_ten_and_reports_their_size"
  "recycle-bin|wdc-core|system|recycle_bin_size_comes_from_the_shell"
  "system-file-size|wdc-core|system|paging_swap_and_hibernation_files_match_the_volume_listing"
  "listed-in-file|wdc-core|rules|vscode_obsolete_extension_needs_the_obsolete_list_no_reference_and_vscode_closed"
  "not-referenced-by|wdc-core|rules|vscode_obsolete_extension_needs_the_obsolete_list_no_reference_and_vscode_closed"
  "process-not-running|wdc-core|rules|vscode_obsolete_extension_needs_the_obsolete_list_no_reference_and_vscode_closed"
  "name-matches-regex|wdc-core|rules|vscode_guid_staging_folder_needs_a_day_and_no_reference"
  "older-than|wdc-core|rules|vscode_guid_staging_folder_needs_a_day_and_no_reference"
  "older-than|wdc-core|apply_flow|a_temp_folder_with_recent_content_is_not_offered_and_an_old_one_is"
  "driver-version|wdc-core|rules|nvidia_artifacts_older_equal_and_newer_than_the_installed_driver"
  "nvidia-steps|wdc-core|rules|nvidia_newer_unknown_and_unversioned_artifacts_get_no_command"
  "local-report-only|wdc-core|rules|a_local_rule_cannot_make_an_item_actionable"
  "local-origin|wdc-core|rules|a_local_rule_cannot_make_an_item_actionable"
  "unknown-flag|wdc-core|rules|large_folders_no_rule_knows_are_flagged"
  "expected-freed|wdc-core|rules|the_cowork_case_two_names_one_outside_expected_freed_zero"
  "expected-freed|wdc-core|apply_flow|a_file_with_a_second_name_outside_the_item_reports_expected_freed_zero"
  "expected-freed|wdc-core|fixtures|a_file_item_with_a_second_name_outside_it_frees_nothing"
  "file-root-size|wdc-core|apply_flow|explain_of_a_file_reports_its_allocation_and_one_file"
  "file-root-size|wdc-core|apply_flow|a_temp_old_file_item_goes_through_the_plan_with_its_real_size"
  "file-root-size|wdc-core|fixtures|a_file_item_reports_its_allocation_and_one_file"
  "profile-local-state|wdc-core|rules|a_user_data_folder_holding_local_state_is_a_browser_profile"
  "profile-local-state|wdc-core|rules|a_local_state_that_cannot_be_looked_up_counts_as_a_profile"
  "profile-vendor|wdc-core|rules|a_known_vendors_user_data_folder_is_a_browser_profile_without_local_state"
  "resolves-outside|wdc-core|apply_windows|an_edge_cache_behind_a_junction_out_of_the_roots_says_where_it_leads"
  "explain-complete|wdc-core|fixtures|an_item_with_an_unreadable_subfolder_is_partial_and_left_out_of_the_plan"
  "plan-complete|wdc-core|fixtures|an_item_with_an_unreadable_subfolder_is_partial_and_left_out_of_the_plan"
  "plan-nothing|wdc-core|apply_flow|a_zero_byte_item_is_left_out_as_nothing_to_free"
  "plan-age|wdc-core|apply_flow|a_plan_older_than_a_day_or_edited_is_refused_whole"
  "plan-held|wdc-core|apply_flow|a_cache_folder_another_program_holds_open_is_left_out_naming_the_holders"
  "plan-held|wdc-core|apply_windows|a_folder_held_by_another_program_is_left_out_of_the_plan_naming_it"
  "apply-held|wdc-core|apply_windows|an_item_held_after_the_plan_is_skipped_as_held_open_with_its_holders"
  "apply-file-id|wdc-core|apply_flow|an_item_replaced_after_planning_is_skipped"
  "apply-file-id|wdc-core|apply_flow|an_item_replaced_after_planning_is_skipped_for_every_quarantine_rule"
  "apply-conditions|wdc-core|apply_flow|a_condition_that_became_false_skips_the_item"
  "apply-conditions|wdc-core|apply_flow|a_condition_that_became_false_skips_the_item_for_every_quarantine_rule"
  "apply-conditions|wdc-cli|apply_cli|a_program_started_after_planning_keeps_its_item"
  "apply-verdict|wdc-core|apply_flow|forbidden_places_and_non_items_are_refused_on_the_real_path"
  "apply-verdict|wdc-core|apply_windows|forbidden_places_are_refused_however_the_path_is_written"
  "apply-rematch|wdc-core|apply_flow|forbidden_places_and_non_items_are_refused_on_the_real_path"
  "apply-link|wdc-core|apply_windows|a_junction_planned_or_swapped_in_moves_nothing"
  "apply-link|wdc-core|apply_windows|a_junction_swapped_in_for_a_shader_or_steam_cache_moves_nothing"
  "quarantine-plain|wdc-core|apply_windows|a_quarantine_folder_that_is_a_link_is_refused"
  "restore-free-path|wdc-core|apply_flow|restore_refuses_when_the_folder_was_recreated"
  "restore-free-path|wdc-core|apply_flow|restore_refuses_when_the_folder_was_recreated_for_every_quarantine_rule"
  "purge-age|wdc-core|apply_flow|early_purge_is_only_for_caches_and_leftovers_that_were_explained"
  "early-purge-class|wdc-core|apply_flow|early_purge_is_only_for_caches_and_leftovers_that_were_explained"
  "early-purge-class|wdc-cli|apply_cli|purge_before_seven_days_is_only_for_caches_and_leftovers_on_both_paths"
  "presence-code|wdc-cli|apply_cli|apply_with_the_desktop_code_then_restore_gives_the_identical_tree"
  "leftover-exact|wdc-core|programs|a_folder_named_exactly_like_the_program_is_reported_and_a_longer_or_shorter_name_is_not"
  "leftover-publisher|wdc-core|programs|a_publisher_folder_is_not_reported_while_another_program_has_that_publisher"
  "leftover-name-installed|wdc-core|programs|a_renamed_publisher_does_not_make_an_installed_program_leave_a_folder"
  "scan-json-says-cut|wdc-core|rc2_polish|scan_json_says_when_it_cut_the_errors_and_links_lists"
  "partial-needs-admin|wdc-core|rc2_polish|a_folder_with_access_errors_below_it_is_a_partial_measurement"
  "programs-keys-unreadable|wdc-core|rc2_polish|programs_say_why_the_leftovers_were_not_checked"
  "inside-allowed-root|wdc-core|rc2_polish|the_verdict_tells_a_root_itself_from_a_place_inside_one"
  "top-limits-lists|wdc-cli|rc2_polish|top_n_limits_the_folders_and_the_files_of_the_human_output"
  "approval-answer|wdc-app|lib|core::approval::tests::a_late_answer_never_approves_another_request"
  "approval-request|wdc-app|lib|core::approval::tests::a_late_failure_or_click_never_touches_another_request"
  "approval-deadline|wdc-app|lib|core::approval::tests::an_answer_after_the_deadline_is_not_taken_even_before_the_waiter_wakes"
  "approval-own-time|wdc-app|lib|core::approval::tests::a_waiter_writes_its_time_left_only_on_its_own_card"
  "approval-own-card|wdc-app|lib|core::approval::tests::a_request_that_ends_leaves_another_requests_card_open"
  "approval-delete-seen|wdc-app|lib|scenarios::deleting_needs_the_whole_list_seen_also_past_the_button"
  "approval-cancel|wdc-app|lib|scenarios::an_agent_disconnected_while_another_change_runs_gets_nothing_moved"
  "approval-explained|wdc-app|lib|scenarios::a_list_not_on_screen_is_not_recorded_as_explained"
  "approval-seen|wdc-app|lib|core::seen::tests::a_row_counts_only_once_its_whole_height_was_shown"
  "approval-drawn|wdc-app|lib|small_tests::what_counts_as_seen_is_what_was_drawn"
  "approval-covered|wdc-app|lib|small_tests::a_row_of_a_request_under_a_tooltip_does_not_count"
  "unseen-sign-kept|wdc-app|lib|small_tests::the_smallest_window_keeps_the_sign_of_what_was_not_seen_beside_an_error"
  "approval-temp-names|wdc-app|lib|scenarios::a_deletion_of_temporary_items_waits_for_every_name"
  "purge-seen|wdc-app|lib|quarantine_tests::a_deletion_needs_its_whole_list_seen_also_past_the_button"
  "click-proof|wdc-app|lib|scenarios::windows_hello_that_appears_by_the_click_is_asked_to_approve"
  "click-proof|wdc-app|lib|quarantine_tests::a_deletion_is_asked_of_windows_hello_when_it_appears_by_the_click"
  "act-actable|wdc-app|lib|review_tests::the_request_counts_only_what_apply_can_act_on_and_the_engine_agrees"
  "answer-press|wdc-app|lib|review_tests::a_press_that_began_before_a_click_counts_does_not_count_when_released_after"
  "answer-press|wdc-app|lib|quarantine_tests::a_press_on_delete_that_began_before_it_counts_does_not_count_when_released_after"
  "answer-second|wdc-app|lib|screen_tests::the_second_click_of_a_double_click_does_not_approve_the_next_request"
  "answer-second|wdc-app|lib|quarantine_tests::the_second_click_of_a_double_click_does_not_answer_a_confirmation_that_came_under_it"
  "purge-listed|wdc-app|lib|quarantine_tests::only_the_listed_items_are_deleted"
  "purge-unchanged|wdc-app|lib|quarantine_tests::an_entry_that_changes_while_windows_hello_asks_is_not_deleted"
  "restore-once|wdc-app|lib|quarantine_tests::an_id_the_quarantine_holds_twice_is_not_restored_and_each_row_keeps_its_button"
  "restore-still|wdc-app|lib|ui::quarantine::tests::a_restore_button_that_came_or_moved_under_the_pointer_waits_again"
  "tip-decision|wdc-app|lib|tips_tests::no_tip_on_a_confirmation"
  "tip-decision|wdc-app|lib|tips_tests::no_tip_in_the_press_that_leaves_a_result"
  "tip-decision|wdc-app|lib|tips_tests::no_tip_in_the_press_that_leaves_a_running_act"
  "assistant-decision|wdc-app|lib|assistant_tests::a_request_that_arrives_closes_it_wherever_it_stands"
  "assistant-decision|wdc-app|lib|assistant_tests::a_request_from_the_first_frame_has_no_panel_and_no_tile"
  "assistant-decision|wdc-app|lib|assistant_tests::a_confirmation_closes_it_and_the_navigation_takes_the_whole_width"
  "assistant-decision|wdc-app|lib|assistant_tests::a_request_during_its_motion_leaves_nothing_on_it"
  "assistant-decision|wdc-app|lib|assistant_tests::while_the_quarantine_is_at_work_there_is_no_assistant"
  "assistant-cover|wdc-app|lib|assistant_tests::what_lies_under_the_panel_is_not_seen_and_counts_once_it_has_gone"
  "restore-covered|wdc-app|lib|assistant_tests::a_list_covered_by_the_panel_counts_from_when_it_is_uncovered"
  "assistant-decision|wdc-app|lib|balloon_tests::while_the_quarantine_is_at_work_there_is_no_balloon"
  "flight-cover|wdc-app|lib|balloon_tests::a_press_sends_a_copy_on_its_way_and_at_rest_nothing_is_drawn"
  "request-folder|wdc-app|lib|balloon_tests::a_folders_name_stays_one_line_and_is_marked_as_a_name"
  "restore-under|wdc-app|lib|assistant_tests::a_press_on_a_restore_under_the_panel_does_nothing"
  "restore-filled|wdc-app|lib|assistant_tests::a_list_the_panel_stood_in_the_place_of_counts_from_when_it_is_drawn_again"
  "panel-second|wdc-app|lib|assistant_tests::the_second_click_does_nothing_on_any_row_that_comes_under_the_pointer"
  "panel-second|wdc-app|lib|assistant_tests::the_second_click_does_not_tick_the_box_that_the_closed_panel_uncovered"
  "talk-name|wdc-app|lib|conversation_tests::no_client_name_reads_as_the_person_or_the_app"
  "talk-draft|wdc-app|lib|conversation_tests::a_decision_in_the_middle_of_a_word_takes_the_panel_at_once_and_keeps_the_draft"
  "assistant-decision|wdc-app|lib|conversation_tests::a_decision_in_the_middle_of_a_word_takes_the_panel_at_once_and_keeps_the_draft"
  "talk-never|wdc-app|lib|conversation_tests::no_field_stands_where_the_agent_never_listened"
  "talk-balloon|wdc-app|lib|conversation_tests::a_balloon_in_a_conversation_leaves_the_draft_and_sends_nothing"
  "talk-given-once|wdc-core|lib|talk::tests::messages_are_given_in_order_and_each_only_once"
  "talk-replying|wdc-core|lib|talk::tests::a_reply_under_way_is_working_however_long_and_its_end_is_not_another_call"
  "talk-paused|wdc-core|lib|talk::tests::nothing_is_given_while_paused"
  "talk-held|wdc-core|lib|talk::tests::a_message_of_an_ended_session_is_held_until_the_person_sends_it_again"
  "mcp-back-first|wdc-cli|bin|mcp::tests::a_message_to_put_back_goes_to_the_app_before_a_reply"
  "mcp-last-look|wdc-cli|bin|mcp::tests::a_cancelled_wait_hands_nothing_over"
  "mcp-cancelled-back|wdc-cli|bin|mcp::tests::served::talking::a_wait_cancelled_after_its_return_puts_the_message_back"
  "mcp-cancelled-back|wdc-cli|bin|mcp::tests::served::talking::a_wait_cancelled_after_its_return_puts_the_message_back_after_a_handshake"
  "talk-no-entry|wdc-core|lib|link::wait_tests::a_wait_makes_no_entry_and_does_not_stop_at_the_pause"
  "mcp-input-ended|wdc-cli|bin|mcp::tests::served::talking::input_that_ends_during_an_ask_gets_no_message"
  "mcp-input-ended|wdc-cli|bin|mcp::tests::served::talking::input_that_ends_during_an_ask_gets_no_message_after_a_handshake"
  "reply-cleaned|wdc-core|lib|tools::tests::a_reply_is_cleaned_and_bounded"
  "reply-flood|wdc-core|lib|talk::tests::a_thousand_replies_show_twenty_and_the_persons_messages_stay"
  "mcp-old-app|wdc-cli|bin|mcp::tests::served::talking::an_old_app_is_asked_once_in_the_whole_process"
  "gpu-heap|wdc-app|lib|tests::the_app_asks_for_a_small_descriptor_heap"
  "gpu-indirect|wdc-app|lib|tests::the_app_takes_only_the_check_of_indirect_draws_off_wgpu"
  "atlas-cap|wdc-app|lib|memory_tests::the_font_atlas_is_never_wider_than_the_cap"
  "minimum-once|wdc-app|lib|minimum_tests::the_smallest_window_is_sent_once_for_each_scale"
)

# The rows of one part. A guard goes with all its rows, and the guards are dealt in the order of
# CASES: first to part 1, second to part 2, and so on. No weights: the time of a guard is mostly
# the rebuild, about the same for each, and none is long enough to decide how long a part takes.
part_rows() { # part parts
  local -A order=()
  local c guard n=0
  for c in "${CASES[@]}"; do
    guard=${c%%|*}
    if [ -z "${order[$guard]+x}" ]; then
      order[$guard]=$n
      n=$((n + 1))
    fi
    if [ $((${order[$guard]} % $2 + 1)) = "$1" ]; then printf '%s\n' "$c"; fi
  done
}

# The proof of the partition. It reads what part_rows gives, and knows nothing of how it splits.
check_parts() { # parts
  local p row rows="" pairs="" differ twice ok=0
  for ((p = 1; p <= $1; p++)); do
    while IFS= read -r row; do
      [ -n "$row" ] || continue
      rows+="$row"$'\n'
      pairs+="$p|${row%%|*}"$'\n'
    done < <(part_rows "$p" "$1")
  done
  # "<" is a row of CASES that no part holds, ">" one that is held more often than listed.
  if ! differ=$(diff <(printf '%s\n' "${CASES[@]}" | LC_ALL=C sort) <(printf '%s' "$rows" | LC_ALL=C sort)); then
    echo "guard-check: the parts do not hold every row of CASES exactly once:" >&2
    echo "$differ" >&2
    ok=1
  fi
  twice=$(printf '%s' "$pairs" | LC_ALL=C sort -u | cut -d'|' -f2 | LC_ALL=C sort | uniq -d)
  if [ -n "$twice" ]; then
    echo "guard-check: guard in more than one part:" $twice >&2
    ok=1
  fi
  return $ok
}

# Sourced by ci/guard-parts-test.sh for the functions above: nothing below runs then.
[ "${BASH_SOURCE[0]}" = "$0" ] || return 0

fail() {
  echo "guard-check: $*" >&2
  exit 2
}
whole() { [[ $1 =~ ^[0-9]{1,6}$ ]] && [ $((10#$1)) -ge 1 ]; }

if [ $# -gt 0 ]; then
  [ $# = 2 ] && [ "$1" = --check-parts ] && whole "$2" || fail "the only arguments are --check-parts N, N from 1"
  check_parts $((10#$2)) || exit 1
  echo "guard-check: $((10#$2)) parts hold every row exactly once and no guard twice"
  exit 0
fi

part_note=""
case "${PART+set}${PARTS+set}" in
  "") ;;
  setset)
    whole "$PART" && whole "$PARTS" || fail "PART and PARTS must be whole numbers from 1, not '$PART' and '$PARTS'"
    PART=$((10#$PART)) PARTS=$((10#$PARTS))
    [ "$PART" -le "$PARTS" ] || fail "PART=$PART is outside 1..$PARTS"
    check_parts "$PARTS" || fail "the split into $PARTS parts is wrong"
    mapfile -t rows < <(part_rows "$PART" "$PARTS")
    [ ${#rows[@]} -gt 0 ] || fail "part $PART of $PARTS holds no guard"
    CASES=("${rows[@]}")
    held=$(printf '%s\n' "${CASES[@]}" | cut -d'|' -f1 | awk '!seen[$0]++' | paste -sd' ' -)
    part_note="Part $PART of $PARTS. Guards in this part: ${held// /, }."
    echo "$part_note"
    ;;
  *) fail "set PART and PARTS together, or neither" ;;
esac
mkdir -p "$(dirname "$REPORT")" "$LOGS"

run_test() { # package target name log
  local target=(--test "$2")
  [ "$2" = lib ] && target=(--lib)
  [ "$2" = bin ] && target=(--bins)
  cargo test --profile "$PROFILE" --locked -p "$1" "${target[@]}" -- --include-ignored --exact "$3" --nocapture >"$4" 2>&1
}

status=0
echo "## Guard check: every correctness test fails without its guarding line" >"$REPORT"
echo >>"$REPORT"
if [ -n "$part_note" ]; then
  echo "$part_note" >>"$REPORT"
  echo >>"$REPORT"
fi

echo "::group::build (unchanged code)"
cargo build --profile "$PROFILE" --locked --workspace --bins || exit 1
echo "::endgroup::"

echo "### Baseline (unchanged code): every test passes" >>"$REPORT"
echo >>"$REPORT"
for c in $(printf '%s\n' "${CASES[@]}" | cut -d'|' -f2-4 | sort -u); do
  IFS='|' read -r pkg target name <<<"$c"
  log="$LOGS/baseline-${name//:/_}.log"
  if run_test "$pkg" "$target" "$name" "$log"; then
    echo "- \`$name\`: passes" >>"$REPORT"
  else
    echo "- \`$name\`: **FAILS on unchanged code**" >>"$REPORT"
    status=1
    tail -n 40 "$log"
  fi
done
echo >>"$REPORT"

echo "| Guard | Removed lines | Test | Without the guard |" >>"$REPORT"
echo "|---|---|---|---|" >>"$REPORT"
for guard in $(printf '%s\n' "${CASES[@]}" | cut -d'|' -f1 | awk '!seen[$0]++'); do
  files=$(grep -rl --include='*.rs' "GUARD-BEGIN($guard)" crates)
  if [ "$(echo "$files" | wc -w)" != 1 ]; then
    echo "| $guard | not found exactly once: $files | | **error** |" >>"$REPORT"
    status=1
    continue
  fi
  file=$files
  begin=$(grep -n "GUARD-BEGIN($guard)" "$file" | cut -d: -f1)
  end=$(grep -n "GUARD-END($guard)" "$file" | cut -d: -f1)
  code=$(sed -n "$((begin + 1)),$((end - 1))p" "$file" | sed 's/^ *//' | tr '\n' ' ' | sed 's/|/\\|/g; s/ *$//')
  where="\`$file:$((begin + 1))-$((end - 1))\`: \`$code\`"
  echo "::group::guard $guard ($file:$begin-$end)"
  sed -i "${begin},${end}d" "$file"
  if ! cargo build --profile "$PROFILE" --locked --workspace --bins >"$LOGS/build-$guard.log" 2>&1; then
    echo "| $guard | $where | (build) | **does not compile** |" >>"$REPORT"
    tail -n 30 "$LOGS/build-$guard.log"
    status=1
    git checkout -- "$file"
    echo "::endgroup::"
    continue
  fi
  for c in "${CASES[@]}"; do
    IFS='|' read -r g pkg target name <<<"$c"
    [ "$g" = "$guard" ] || continue
    log="$LOGS/$guard-${name//:/_}.log"
    if run_test "$pkg" "$target" "$name" "$log"; then
      echo "| $guard | $where | \`$name\` | **still passes (guard survived)** |" >>"$REPORT"
      status=1
    elif grep -q "GUARD-CHECK failed" "$log"; then
      msg=$(grep -m1 -o "GUARD-CHECK failed.*" "$log" | cut -c1-160 | sed 's/|/\\|/g')
      echo "| $guard | $where | \`$name\` | fails: $msg |" >>"$REPORT"
    else
      echo "| $guard | $where | \`$name\` | **fails for another reason** (see logs) |" >>"$REPORT"
      tail -n 30 "$log"
      status=1
    fi
  done
  git checkout -- "$file"
  echo "::endgroup::"
done
cat "$REPORT"
exit $status
