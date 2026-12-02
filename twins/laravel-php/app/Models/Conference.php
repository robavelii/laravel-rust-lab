<?php

namespace App\Models;

use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\Relations\HasMany;

class Conference extends Model
{
    protected function casts(): array
    {
        return [
            'starts_on' => 'date',
            'cfp_closes_at' => 'datetime',
        ];
    }

    public function talks(): HasMany
    {
        return $this->hasMany(Talk::class);
    }

    public function isCfpOpen(): bool
    {
        return $this->cfp_closes_at->isFuture();
    }
}
