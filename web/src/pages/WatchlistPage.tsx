import { useState } from 'react'
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query'
import { Trash2 } from 'lucide-react'
import { api } from '@/api/client'
import { Card, CardTitle } from '@/components/ui/Card'
import { Table, Th, Td, Tr } from '@/components/ui/Table'
import { Button } from '@/components/ui/Button'
import { Input, Select } from '@/components/ui/Input'
import { shortAddr, mintUrl } from '@/lib/fmt'

export function WatchlistPage() {
  const qc = useQueryClient()
  const { data: wallets = [] } = useQuery({
    queryKey: ['watchedWallets'],
    queryFn: api.getWatchedWallets,
    refetchInterval: 10000,
  })

  const [address, setAddress] = useState('')
  const [label, setLabel] = useState('')
  const [listType, setListType] = useState<'copy_trade' | 'conviction'>('copy_trade')

  const addMutation = useMutation({
    mutationFn: () => api.addWatchedWallet(address, label, listType),
    onSuccess: () => {
      qc.invalidateQueries({ queryKey: ['watchedWallets'] })
      setAddress('')
      setLabel('')
    },
  })

  const removeMutation = useMutation({
    mutationFn: (id: number) => api.removeWatchedWallet(id),
    onSuccess: () => qc.invalidateQueries({ queryKey: ['watchedWallets'] }),
  })

  return (
    <div className="p-4 space-y-4">
      {/* Add wallet */}
      <Card>
        <CardTitle>Add Watched Wallet</CardTitle>
        <div className="flex flex-wrap gap-2 items-end">
          <div className="flex-1 min-w-48">
            <Input
              label="Wallet address"
              placeholder="Base58 public key"
              value={address}
              onChange={(e) => setAddress(e.target.value)}
            />
          </div>
          <div className="w-40">
            <Input
              label="Label (optional)"
              placeholder="e.g. whale_01"
              value={label}
              onChange={(e) => setLabel(e.target.value)}
            />
          </div>
          <div className="w-40">
            <Select
              label="List type"
              value={listType}
              onChange={(e) => setListType(e.target.value as 'copy_trade' | 'conviction')}
            >
              <option value="copy_trade">Copy Trade</option>
              <option value="conviction">Conviction</option>
            </Select>
          </div>
          <Button
            loading={addMutation.isPending}
            disabled={!address}
            onClick={() => addMutation.mutate()}
          >
            Add
          </Button>
        </div>
        {addMutation.isError && (
          <p className="text-xs text-red-400 mt-2">{String(addMutation.error)}</p>
        )}
      </Card>

      {/* Wallet list */}
      <Card>
        <CardTitle>Watched Wallets ({wallets.length})</CardTitle>
        <Table>
          <thead>
            <tr>
              <Th>Address</Th>
              <Th>Label</Th>
              <Th>Type</Th>
              <Th>Enabled</Th>
              <Th>Added</Th>
              <Th></Th>
            </tr>
          </thead>
          <tbody>
            {wallets.map((w) => (
              <Tr key={w.id}>
                <Td mono>
                  <a
                    href={mintUrl(w.address)}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="text-brand hover:underline"
                  >
                    {shortAddr(w.address)}
                  </a>
                </Td>
                <Td>{w.label || '—'}</Td>
                <Td>
                  <span className={w.list_type === 'conviction' ? 'badge-orange' : 'badge-brand'}>
                    {w.list_type}
                  </span>
                </Td>
                <Td>
                  {w.enabled ? (
                    <span className="badge-green">active</span>
                  ) : (
                    <span className="badge-gray">paused</span>
                  )}
                </Td>
                <Td mono>{new Date(w.added_at).toLocaleDateString()}</Td>
                <Td>
                  <Button
                    size="sm"
                    variant="ghost"
                    loading={removeMutation.isPending}
                    onClick={() => removeMutation.mutate(w.id)}
                    className="text-red-400 hover:text-red-300"
                  >
                    <Trash2 size={12} />
                  </Button>
                </Td>
              </Tr>
            ))}
          </tbody>
        </Table>
      </Card>
    </div>
  )
}
