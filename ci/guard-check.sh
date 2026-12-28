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
set -u
cd "$(dirname "$0")/.."

PROFILE="${PROFILE:-ci-test}"
REPORT="${REPORT:-ci-out/guard-check.md}"
LOGS="${LOGS:-ci-out/guard-logs}"
mkdir -p "$(dirname "$REPORT")" "$LOGS"

# guard | package | test target (lib for the library's unit tests) | test name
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
)

run_test() { # package target name log
  local target=(--test "$2")
  [ "$2" = lib ] && target=(--lib)
  cargo test --profile "$PROFILE" --locked -p "$1" "${target[@]}" -- --include-ignored --exact "$3" --nocapture >"$4" 2>&1
}

status=0
echo "## Guard check: every correctness test fails without its guarding line" >"$REPORT"
echo >>"$REPORT"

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
