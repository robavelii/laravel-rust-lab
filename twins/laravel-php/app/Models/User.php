<?php

namespace App\Models;

use Illuminate\Foundation\Auth\User as Authenticatable;

/**
 * A row of Podium's `users` table. The twin never writes users.
 */
class User extends Authenticatable
{
    protected $hidden = ['password', 'remember_token'];
}
