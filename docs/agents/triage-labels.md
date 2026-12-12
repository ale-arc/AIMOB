# Triage Labels

| Papel canônico | Rótulo no tracker | Significado |
| --- | --- | --- |
| `needs-triage` | `needs-triage` | A issue precisa de avaliação do mantenedor |
| `needs-info` | `needs-info` | Aguarda informações adicionais |
| `ready-for-agent` | `ready-for-agent` | Especificada e pronta para agente |
| `ready-for-human` | `ready-for-human` | Requer implementação humana |
| `wontfix` | `wontfix` | Não será tratada |

Fora dos papéis canônicos, `needs-owner` marca a issue parada à espera de uma decisão ou ação do dono. Nenhum agente a pega para implementar; ela sai pela skill `decidir`, que registra a escolha do dono na issue e troca `needs-owner` e `ready-for-human` por `ready-for-agent`, ou por `wontfix` quando a decisão é não fazer.

Quando uma skill mencionar um papel de triagem, use o rótulo correspondente desta tabela.
