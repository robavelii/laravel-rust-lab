<?php

namespace App\Providers;

use App\Models\User;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Auth;
use Illuminate\Support\ServiceProvider;

class AppServiceProvider extends ServiceProvider
{
    public function register(): void
    {
        //
    }

    public function boot(): void
    {
        // Podium's API tokens: personal_access_tokens(token_hash = sha256 hex of the plain token).
        // Not Sanctum: Podium's table has no tokenable_* / abilities columns and no "id|" prefix.
        Auth::viaRequest('podium-token', function (Request $request): ?User {
            $plain = $request->bearerToken();

            if ($plain === null || $plain === '') {
                return null;
            }

            return User::query()
                ->select('users.*')
                ->join('personal_access_tokens', 'personal_access_tokens.user_id', '=', 'users.id')
                ->where('personal_access_tokens.token_hash', hash('sha256', $plain))
                ->first();
        });
    }
}
