# Laravel 13 on PHP 8.5, served by Octane + FrankenPHP (worker mode), as in Laravel's own benchmark.
FROM composer:2.11.3 AS composer

FROM dunglas/frankenphp:1.14.0-php8.5.13-bookworm

# pdo_pgsql for Podium's Postgres, pcntl for Octane's signal handling, zip for composer.
RUN install-php-extensions pdo_pgsql pcntl zip

COPY --from=composer /usr/bin/composer /usr/bin/composer
RUN cp "$PHP_INI_DIR/php.ini-production" "$PHP_INI_DIR/php.ini"
COPY docker/php.ini "$PHP_INI_DIR/conf.d/zz-podium.ini"

WORKDIR /app

# Dependencies first, so code edits don't bust the vendor layer.
COPY composer.json composer.lock ./
RUN composer install --no-dev --no-scripts --no-autoloader --no-interaction --prefer-dist

COPY . .
RUN mkdir -p storage/framework/cache/data storage/framework/views storage/logs bootstrap/cache \
    && composer dump-autoload --no-dev --classmap-authoritative --no-interaction \
    && php artisan route:cache \
    && php artisan event:cache

COPY docker/entrypoint.sh /usr/local/bin/podium-entrypoint
RUN chmod +x /usr/local/bin/podium-entrypoint

ENV APP_ENV=production \
    APP_DEBUG=false \
    OCTANE_WORKERS=4 \
    OCTANE_MAX_REQUESTS=500

EXPOSE 8000
ENTRYPOINT ["podium-entrypoint"]
