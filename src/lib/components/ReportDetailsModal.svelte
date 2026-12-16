<script lang="ts">
  import { t } from "../i18n/index.svelte";
  import Modal from "./Modal.svelte";

  export interface DetailColumn {
    key: string;
    label: string;
    numeric?: boolean;
  }

  export type DetailRow = Record<string, string | number>;

  interface Props {
    title: string;
    subtitle?: string;
    columns: DetailColumn[];
    rows: DetailRow[];
    totals?: DetailRow | null;
    onclose: () => void;
  }

  let { title, subtitle = "", columns, rows, totals = null, onclose }: Props = $props();
</script>

<Modal {title} {subtitle} width={760} {onclose}>
  <div class="details-table-wrap">
    <table class="data-table details-table">
      <thead>
        <tr>
          {#each columns as column (column.key)}
            <th scope="col" class:numeric={column.numeric}>{column.label}</th>
          {/each}
        </tr>
      </thead>
      <tbody>
        {#each rows as row, rowIndex (rowIndex)}
          <tr>
            {#each columns as column (column.key)}
              <td class:numeric={column.numeric}>{row[column.key] ?? ""}</td>
            {/each}
          </tr>
        {/each}
      </tbody>
      {#if totals}
        <tfoot>
          <tr>
            {#each columns as column, columnIndex (column.key)}
              <td class:numeric={column.numeric}>
                {columnIndex === 0 ? t("commonTotals") : (totals[column.key] ?? "")}
              </td>
            {/each}
          </tr>
        </tfoot>
      {/if}
    </table>
  </div>
</Modal>
